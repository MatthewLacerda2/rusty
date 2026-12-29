//! That the size params are real metres: a bigger tile holds more of the same surface.

use rusty::snyder::Image;
use serde_json::{json, Value};

use super::maps::spread_at;
use super::surfaces::tilt;
use super::{bake, doc, graphs_in, library};

fn declaring(param: &str) -> Vec<String> {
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
fn small(path: &str, mut params: Value, map: &str) -> Image {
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
fn joints_can_be_left_out() {
    let edge = |path: &str, joints: bool| {
        let normal = small(path, json!({ "joints": joints, "wear": 0 }), "normal");
        let z = normal.pixels().iter().map(|p| 1.0 - p[2]).collect();
        spread_at(z, 0.99)
    };
    let jointed = declaring("joints");
    assert!(jointed.len() >= 6, "{jointed:?}");
    for path in jointed {
        let (on, off) = (edge(&path, true), edge(&path, false));
        assert!(off < on * 0.75, "{path}: joints {on:.4}, without {off:.4}");
    }
}

#[test]
fn marks_can_be_left_out() {
    for path in declaring("mark_m") {
        let base = |mark: f32| small(&path, json!({ "mark_m": mark, "wear": 0.5 }), "base_color");
        assert!(base(0.0) != base(0.1), "{path}: `mark_m` changes nothing");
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
