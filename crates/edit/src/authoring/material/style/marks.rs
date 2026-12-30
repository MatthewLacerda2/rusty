//! Stains, soot and fading: a detail layer that repeats every 17 m over a broad part's own maps,
//! one map a family.

use std::path::Path;

use rusty_components::DetailLayer;
use rusty_core::paths::to_slash;
use rusty_scene::MaterialAsset;
use serde_json::{json, Map};

use super::class::Class;
use super::file::{Row, Style};
use super::key;
use super::recipe::{graph_recipe, Made};

/// Metres one repeat covers, prime to the tiles below it.
const REPEAT: f64 = 17.0;

const TEXELS: u32 = 512;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Marks {
    Wall,
    Ground,
    Metal,
}

impl Marks {
    pub const ALL: [Marks; 3] = [Marks::Wall, Marks::Ground, Marks::Metal];

    pub fn name(self) -> &'static str {
        match self {
            Marks::Wall => "wall",
            Marks::Ground => "ground",
            Marks::Metal => "metal",
        }
    }
}

/// Everything of the layer but its map.
pub(super) fn layer(
    style: &Style,
    row: &Row,
    class: Class,
    tile: f64,
) -> Option<(Marks, DetailLayer)> {
    let marks = row
        .marks
        .filter(|_| class == Class::Broad && style.wear > 0.0)?;
    // A little wear shows most of them: the albedo moves by the scale's square, 0.7 of it at 0.25.
    let strength = style.wear.powf(0.125) as f32;
    let layer = DetailLayer {
        tiling: [(tile / REPEAT) as f32; 2],
        shift_per_object: true,
        albedo_scale: strength,
        normal_scale: 0.0,
        smoothness_scale: strength,
        ..DetailLayer::default()
    };
    Some((marks, layer))
}

fn prefix(style: &Style) -> String {
    format!("{}.marks.", style.name)
}

/// The map set `marks` reads, as a material of its own.
pub(super) fn set(style: &Style, marks: Marks) -> Result<Made, String> {
    let name = marks.name();
    let path = format!("engine/textures/library/marks/{name}.graph.json");
    let params = Map::from_iter([("tile_m".to_string(), json!(REPEAT))]);
    let texels = (style.texels_per_m.ceil() as u32).next_power_of_two();
    let outputs = Map::from_iter([("detail".to_string(), json!("m.detail"))]);
    let seed = key::pick("", name, style.seed) | 1;
    let recipe = graph_recipe(&path, params, texels.clamp(64, TEXELS), seed, outputs)?;
    let key = format!("{}{name}", prefix(style));
    Ok(Made {
        maps: key.clone(),
        key,
        asset: MaterialAsset {
            maps_recipe: Some(recipe),
            ..MaterialAsset::default()
        },
        marks: None,
    })
}

/// A layer changed by hand stays, unless it reads a map of this style's that the style now
/// does not give it.
pub(super) fn dress(
    asset: &mut MaterialAsset,
    wanted: Option<DetailLayer>,
    style: &Style,
    dir: &Path,
) {
    let ours = format!("{}/{}", to_slash(dir).trim_end_matches('/'), prefix(style));
    let stays = asset.detail.as_ref().is_some_and(|held| {
        let map = held.map.as_ref();
        map == wanted.as_ref().and_then(|w| w.map.as_ref())
            || !map.is_some_and(|m| m.as_str().starts_with(&ours))
    });
    if !stays {
        asset.detail = wanted;
    }
}
