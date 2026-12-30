//! A part's recipe: real sizes never stretch, its width decides which of them it has.

use rusty_core::project::ContentRoots;
use rusty_scene::MaterialAsset;
use rusty_snyder::graph::ParamType;
use rusty_snyder::TextureRecipe;
use serde_json::{json, Map, Value};

use super::class::Class;
use super::faces::Strip;
use super::file::{Faults, Look, Row, Style, Variants};
use super::key::{self, Variant};
use crate::authoring::material::load_recipe;

const MAPS: [&str; 5] = ["base_color", "normal", "roughness", "metallic", "occlusion"];

/// Nothing narrower than this many texels survives a bake.
const LEAST_TEXELS: f64 = 2.0;

pub(super) struct Part {
    pub width: f32,
    pub strip: Option<Strip>,
    /// `key::pick`'s number for its model and surface.
    pub pick: u32,
}

pub(super) struct Made {
    pub key: String,
    /// The key its map files are named by.
    pub maps: String,
    pub asset: MaterialAsset,
}

/// A unit laid across a floor, in tenths of a millimetre.
fn laid(row: &Row, strip: &Strip) -> Option<(f64, [u32; 2])> {
    let whole = row.value(row.units.first()?)?;
    let width = f64::from(strip.width);
    let slab = (width / (width / whole).round().max(1.0) * 1e4).round();
    // A joint is 8 mm wide: 2 mm off its edge is on it.
    let start = strip.start.map(|low| {
        let at = low.map_or(0.0, |low| (f64::from(low) * 1e4).rem_euclid(slab).round());
        match at > 20.0 && at < slab - 20.0 {
            true => at as u32,
            false => 0,
        }
    });
    (slab >= 1.0).then_some((slab, start))
}

pub(super) fn make(style: &Style, surface: &str, row: &Row, part: &Part) -> Result<Made, String> {
    let class = Class::of(part.width);
    let variant = match (class, row.variants) {
        (Class::Broad, Variants::PerModel) => Variant::Model(part.pick),
        (Class::Broad, Variants::Count(n)) => Variant::Listed(part.pick % n),
        _ => Variant::Listed(0),
    };
    let mut params = Map::new();
    params.extend(row.params.clone());

    let laid = match (row.fit, &part.strip) {
        (true, Some(strip)) if class != Class::Fine => laid(row, strip),
        _ => None,
    };
    let sizes: Vec<f64> = match laid {
        Some((slab, _)) => vec![slab / 1e4],
        None => row.units.iter().filter_map(|u| row.value(u)).collect(),
    };
    let long = sizes.iter().copied().fold(0.0, f64::max);
    let short = sizes.iter().copied().fold(f64::INFINITY, f64::min);
    let fits = match row.fit {
        true => laid.is_some(),
        false => class != Class::Fine && f64::from(part.width) >= 3.0 * short,
    };
    let mut joints = !sizes.is_empty() && fits;
    let mut tile = class.tile();
    if joints {
        let jointed = metres(long * (class.tile() / long - 1e-3).ceil().max(1.0));
        let across = |m: f64| m * resolution(style, jointed) as f64 / jointed;
        joints = (row.value("joint_m")).is_none_or(|joint| across(joint) >= LEAST_TEXELS);
        if joints {
            tile = jointed;
        }
    }
    let size = resolution(style, tile);
    let mark = match class.mark() * f64::from(size) / tile {
        texels if texels >= LEAST_TEXELS => class.mark(),
        _ => 0.0,
    };
    params.insert("tile_m".into(), json!(tile));
    for (name, value) in [
        ("mark_m", mark),
        ("wear", metres(style.wear * class.wear())),
    ] {
        if row.takes(name, ParamType::Number) {
            params.insert(name.into(), json!(value));
        }
    }
    if row.takes("joints", ParamType::Bool) {
        params.insert("joints".into(), json!(joints));
    }
    if !row.colors.is_empty() {
        let color = &row.colors[variant.number() as usize % row.colors.len()];
        params.insert("tint".into(), color.clone());
    }

    let mut maps = key::maps_key(&style.name, surface, class, variant);
    let mut key = maps.clone();
    let mut offset = [0.0; 2];
    if let (true, Some((slab, start))) = (joints, laid) {
        params.insert(row.units[0].clone(), json!(slab / 1e4));
        maps = format!("{maps}.{slab}");
        key = key::shifted(&maps, start);
        let [u, v] = start.map(|at| f64::from(at) / 1e4 / tile);
        // `uv_st` turns v over, so tiling counts from the image's bottom edge.
        offset = [-u as f32, (1.0 - 1.0 / tile + v) as f32];
    }
    // A seed of 0 leaves the graph's own.
    let seed = key::pick("", surface, style.seed ^ variant.number().rotate_left(8)) | 1;
    let recipe = instance(row, params, size, seed)?;
    let metal = recipe.outputs.contains_key("metallic");
    let repeat = (1.0 / tile) as f32;
    let asset = MaterialAsset {
        roughness: 1.0,
        metallic: if metal { 1.0 } else { 0.0 },
        tiling: [repeat; 2],
        offset,
        maps_recipe: Some(recipe),
        ..MaterialAsset::default()
    };
    Ok(Made { key, maps, asset })
}

fn metres(m: f64) -> f64 {
    (m * 1e4).round() / 1e4
}

fn resolution(style: &Style, tile: f64) -> u32 {
    let texels = (tile * style.texels_per_m).ceil().clamp(1.0, 2048.0) as u32;
    texels.next_power_of_two().clamp(256, 2048)
}

fn instance(
    row: &Row,
    params: Map<String, Value>,
    size: u32,
    seed: u32,
) -> Result<TextureRecipe, String> {
    let mut outputs = Map::new();
    outputs.insert("base_color".into(), json!("m"));
    for map in MAPS {
        if row.graph.outputs.contains_key(map) {
            outputs.insert(map.into(), json!(format!("m.{map}")));
        }
    }
    let doc = json!({
        "resolution": size,
        "nodes": [{ "id": "m", "op": "graph", "path": row.path, "params": params, "seed": seed }],
        "outputs": outputs,
    });
    serde_json::from_value(doc).map_err(|e| e.to_string())
}

/// A graph that cannot bake at some size is a fault of the file.
pub(super) fn try_all(style: &Style, roots: &ContentRoots, faults: &mut Faults) {
    for (surface, look) in &style.surfaces {
        let Look::Graph(row) = look else {
            continue;
        };
        for width in [0.05, 0.5, 100.0] {
            let part = Part {
                width,
                strip: None,
                pick: 0,
            };
            let made = make(style, surface, row, &part);
            let recipe = made.map(|m| m.asset.maps_recipe);
            let loaded = recipe.and_then(|r| match r {
                Some(recipe) => load_recipe(&recipe, roots).map(|_| ()),
                None => Ok(()),
            });
            if let Err(e) = loaded {
                faults.add(&format!("surfaces.{surface}"), e);
                break;
            }
        }
    }
}

#[cfg(test)]
#[path = "recipe_tests.rs"]
mod tests;
