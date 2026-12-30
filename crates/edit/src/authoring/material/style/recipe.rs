//! A part's recipe: real sizes never stretch, its width decides which of them it has.

use rusty_components::DetailLayer;
use rusty_core::project::ContentRoots;
use rusty_scene::MaterialAsset;
use rusty_snyder::graph::ParamType;
use rusty_snyder::TextureRecipe;
use serde_json::{json, Map, Value};

use super::class::Class;
use super::faces::Strip;
use super::file::{Faults, Look, Row, Style, Variants};
use super::key::{self, Variant};
use super::marks::{self, Marks};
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
    pub marks: Option<(Marks, DetailLayer)>,
}

/// A unit laid across a floor, in tenths of a millimetre, at a size the graph takes.
fn laid(row: &Row, strip: &Strip) -> Laid {
    let unit = row.units.first()?;
    let decl = row.graph.params.get(unit)?;
    let width = f64::from(strip.width);
    let fewest = decl
        .max
        .map_or(1.0, |max| (width / max - 1e-3).ceil().max(1.0));
    let most = decl.min.filter(|min| *min > 0.0);
    let most = most.map_or(f64::INFINITY, |min| (width / min + 1e-3).floor());
    let count = (width / row.value(unit)?).round().max(fewest).min(most);
    let slab = (width / count * 1e4).round();
    decl.check(unit, &json!(slab / 1e4)).ok()?;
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

type Laid = Option<(f64, [u32; 2])>;

/// The repeat, and whether joints show.
fn layout(style: &Style, row: &Row, part: &Part, laid: Laid) -> (f64, bool) {
    let class = Class::of(part.width);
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
    if sizes.is_empty() || !fits {
        return (class.tile(), false);
    }
    let jointed = metres(long * (class.tile() / long - 1e-3).ceil().max(1.0));
    let across = |m: f64| m * f64::from(resolution(style, jointed)) / jointed;
    let drawn = row.value("joint_m").map_or(short, |joint| joint.min(short));
    match across(drawn) < LEAST_TEXELS {
        true => (class.tile(), false),
        false => (jointed, true),
    }
}

fn params(style: &Style, row: &Row, class: Class, tile: f64) -> Map<String, Value> {
    let mut params = Map::new();
    params.extend(row.params.clone());
    params.insert("tile_m".into(), json!(tile));
    let mark = match class.mark() * f64::from(resolution(style, tile)) / tile {
        texels if texels >= LEAST_TEXELS => class.mark(),
        _ => 0.0,
    };
    let wear = metres(style.wear * class.wear());
    for (name, value) in [("mark_m", mark), ("wear", wear)] {
        if row.takes(name, ParamType::Number) {
            params.insert(name.into(), json!(value));
        }
    }
    params
}

pub(super) fn make(style: &Style, surface: &str, row: &Row, part: &Part) -> Result<Made, String> {
    let class = Class::of(part.width);
    let variant = match (class, row.variants) {
        (Class::Broad, Variants::PerModel) => Variant::Model(part.pick),
        (Class::Broad, Variants::Count(n)) => Variant::Listed(part.pick % n),
        _ => Variant::Listed(0),
    };
    let laid = match (row.fit, &part.strip) {
        (true, Some(strip)) if class != Class::Fine => laid(row, strip),
        _ => None,
    };
    let (tile, joints) = layout(style, row, part, laid);
    let mut params = params(style, row, class, tile);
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
    } else if !joints && !row.units.is_empty() && class != Class::Fine {
        maps = key::plain(&maps);
        key = maps.clone();
    }
    // A seed of 0 leaves the graph's own.
    let seed = key::pick("", surface, style.seed ^ variant.number().rotate_left(8)) | 1;
    let recipe = instance(row, params, resolution(style, tile), seed)?;
    let metal = recipe.outputs.contains_key("metallic");
    let asset = MaterialAsset {
        roughness: 1.0,
        metallic: if metal { 1.0 } else { 0.0 },
        tiling: [(1.0 / tile) as f32; 2],
        offset,
        maps_recipe: Some(recipe),
        ..MaterialAsset::default()
    };
    let marks = marks::layer(style, row, class, tile);
    Ok(Made {
        key,
        maps,
        asset,
        marks,
    })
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
    graph_recipe(&row.path, params, size, seed, outputs)
}

pub(super) fn graph_recipe(
    path: &str,
    params: Map<String, Value>,
    size: u32,
    seed: u32,
    outputs: Map<String, Value>,
) -> Result<TextureRecipe, String> {
    let doc = json!({
        "resolution": size,
        "nodes": [{ "id": "m", "op": "graph", "path": path, "params": params, "seed": seed }],
        "outputs": outputs,
    });
    serde_json::from_value(doc).map_err(|e| e.to_string())
}

fn trials(row: &Row) -> Vec<(f32, Option<Strip>)> {
    let mut trials = vec![(0.05, None), (0.5, None), (100.0, None)];
    let unit = row.units.first().filter(|_| row.fit);
    if let Some((unit, whole)) = unit.and_then(|u| Some((u, row.value(u)?))) {
        let least = row.graph.params.get(unit).and_then(|d| d.min);
        let widths = [least, Some(whole), Some(whole * 1.49)];
        for width in widths.into_iter().flatten().filter(|w| *w > 0.0) {
            let (width, start) = (width as f32, [Some(0.0), None]);
            trials.push((100.0, Some(Strip { width, start })));
        }
    }
    trials
}

pub(super) fn try_all(style: &Style, roots: &ContentRoots, faults: &mut Faults) {
    for (surface, look) in &style.surfaces {
        let Look::Graph(row) = look else {
            continue;
        };
        for (width, strip) in trials(row) {
            let part = Part {
                width,
                strip,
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
