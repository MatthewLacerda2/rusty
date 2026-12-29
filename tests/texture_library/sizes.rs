//! That the size params are real metres: a bigger tile holds more of the same surface.

use rusty::snyder::Image;
use serde_json::{json, Value};

use super::maps::spread_at;
use super::surfaces::tilt;
use super::{bake, doc, graphs_in, library};

fn normal_of(path: &str, params: Value) -> Image {
    bake(path, params, 0, &["normal"], 256).remove(0)
}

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
        let small = bake(&path, json!({ "tile_m": 0.25 }), 0, &["normal"], 128).remove(0);
        let (small, big) = (
            tilt(&small),
            tilt(&normal_of(&path, json!({ "tile_m": 0.5 }))),
        );
        let ratio = big / small;
        assert!(
            (0.8..1.25).contains(&ratio),
            "{m}: {small:.1}° then {big:.1}°"
        );
    }
}

#[test]
fn depth_joints_and_marks_each_do_what_they_say() {
    for path in declaring("depth_m") {
        let flat = json!({ "tile_m": 0.5, "depth_m": 0, "grain_m": 0, "joint_depth_m": 0 });
        let own = doc(&path);
        let known = flat.as_object().unwrap().clone().into_iter();
        let flat: Value = known.filter(|(k, _)| !own["params"][k].is_null()).collect();
        assert!(
            tilt(&normal_of(&path, flat)) < 0.1,
            "{path}: depth 0 is not flat"
        );
    }
    let edge = |path: &str, joints: bool| {
        let normal = normal_of(path, json!({ "tile_m": 0.5, "joints": joints, "wear": 0 }));
        let z = normal.pixels().iter().map(|p| 1.0 - p[2]).collect();
        spread_at(z, 0.99)
    };
    let jointed = declaring("joints");
    assert!(jointed.len() >= 6, "{jointed:?}");
    for path in jointed {
        let (on, off) = (edge(&path, true), edge(&path, false));
        assert!(off < on * 0.75, "{path}: joints {on:.4}, without {off:.4}");
    }
    for path in declaring("mark_m") {
        let base = |mark: f32| {
            let params = json!({ "tile_m": 0.5, "mark_m": mark, "wear": 0.5 });
            bake(&path, params, 0, &["base_color"], 128).remove(0)
        };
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
