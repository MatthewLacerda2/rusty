//! That the size params are real metres: a bigger tile holds more of the same surface.

use rusty::snyder::Image;
use serde_json::{json, Value};

use super::surfaces::tilt;
use super::{bake, doc, graphs_in, library};

pub fn declaring(param: &str) -> Vec<String> {
    let all = graphs_in(&library()).into_iter();
    all.filter(|p| !doc(p)["params"][param].is_null()).collect()
}

#[test]
fn a_bigger_tile_keeps_its_relief_as_steep() {
    // Surfaces whose units fit the swatch many times over.
    for m in [
        "asphalt",
        "stone_smooth",
        "steel_tread_plate",
        "fabric_carpet",
    ] {
        let path = format!("engine/textures/library/{m}.graph.json");
        let big = bake(&path, json!({ "tile_m": 0.5 }), 0, &["normal"], 256).remove(0);
        let (small, big) = (tilt(&small(&path, json!({}), "normal")), tilt(&big));
        let ratio = big / small;
        assert!(
            (0.8..1.25).contains(&ratio),
            "{m}: {small:.1}° then {big:.1}°"
        );
    }
}

/// A quarter metre of it, at 512 texels a metre.
pub fn small(path: &str, mut params: Value, map: &str) -> Image {
    params["tile_m"] = json!(0.25);
    bake(path, params, 0, &[map], 128).remove(0)
}

#[test]
fn no_depth_is_flat() {
    for path in declaring("depth_m") {
        let mut none = json!({ "depth_m": 0 });
        for own in ["grain_m", "joint_depth_m"] {
            if !doc(&path)["params"][own].is_null() {
                none[own] = json!(0);
            }
        }
        let tilt = tilt(&small(&path, none, "normal"));
        assert!(tilt < 0.1, "{path}: {tilt:.1}° at depth 0");
    }
}

#[test]
fn every_board_shows_its_gap_wherever_it_falls_between_texels() {
    let path = "engine/textures/library/wood_planks.graph.json";
    // Fourteen rows of 73.1 texels at 512 a metre: the gaps meet the texels at seven phases.
    let params = json!({ "tile_m": 2, "board_m": 0.15, "wear": 0 });
    let base = bake(path, params, 0, &["base_color"], 1024).remove(0);
    let line = |y: i64| {
        let along = (0..1024).map(|x| base.get_wrapped(x, y)[0]);
        along.sum::<f32>() / 1024.0
    };
    for row in 0..14 {
        let side = (row * 1024 / 14) as i64;
        let gap = (side - 3..=side + 2).map(line).fold(1.0, f32::min);
        let face = line(side - 12).min(line(side + 12));
        assert!(gap < 0.75 * face, "row {row}: gap {gap:.3}, face {face:.3}");
    }
}

#[test]
fn a_tie_hole_is_as_large_in_any_panel() {
    let path = "engine/textures/library/concrete_poured.graph.json";
    // Only the holes darken the colour with `joints`: their area, each, in square metres.
    let hole = |tile: f32, panel: f32, holes: f32| {
        let base = |joints: bool| {
            let params = json!({ "tile_m": tile, "panel_m": panel, "joints": joints });
            bake(path, params, 0, &["base_color"], 512).remove(0)
        };
        let (with, without) = (base(true), base(false));
        let texels = with.pixels().iter().zip(without.pixels());
        let dark = texels.filter(|(a, b)| a[0] < b[0] * 0.95).count() as f32;
        dark / (512.0 * 512.0) * tile * tile / holes
    };
    let (small, large) = (hole(2.0, 1.0, 16.0), hole(4.0, 2.0, 16.0));
    let ratio = large / small;
    assert!((0.8..1.25).contains(&ratio), "{small} m², then {large} m²");
}

/// Occlusion reads the relief as deep as the normal map does.
#[test]
fn occlusion_and_normal_agree_on_the_depth() {
    for path in graphs_in(&library()) {
        let doc = doc(&path);
        let nodes = doc["nodes"].as_array().unwrap();
        let by = |op: &str| nodes.iter().find(|n| n["op"] == op).unwrap();
        let (normal, ao) = (by("bump_to_normal"), by("ambient_occlusion"));
        assert_eq!(normal["inputs"], ao["inputs"], "{path}");
        assert_eq!(normal["strength"], ao["depth"], "{path}");
    }
}

#[test]
fn the_smallest_and_largest_sizes_bake_finite() {
    for path in graphs_in(&library()) {
        let params = &doc(&path)["params"];
        for limit in ["min", "max"] {
            let metres = params.as_object().unwrap().iter();
            let at = metres.filter(|(k, _)| k.ends_with("_m"));
            let at: Value = at.map(|(k, d)| (k.clone(), d[limit].clone())).collect();
            for map in bake(&path, at, 0, &["base_color", "normal", "roughness"], 16) {
                let finite = |p: &[f32; 4]| p.iter().all(|c| c.is_finite());
                assert!(map.pixels().iter().all(finite), "{path} at its {limit}");
            }
        }
        // One size at its limit, the rest real.
        for tile in [0.05, 64.0] {
            bake(
                &path,
                json!({ "tile_m": tile }),
                0,
                &["base_color", "normal"],
                16,
            );
        }
    }
}
