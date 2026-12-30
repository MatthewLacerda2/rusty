//! That joints and marks can be left out, and what is then left is the plain surface.

use serde_json::json;

use super::maps::{seam, spread_at};
use super::sizes::{declaring, small};
use super::surfaces::swatch;
use super::{bake, graphs_in, library, OUTPUTS};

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
fn a_surface_without_joints_tiles() {
    for path in declaring("joints") {
        let (params, res) = swatch(&path, json!({ "joints": false, "wear": 1 }));
        for (name, map) in OUTPUTS.iter().zip(bake(&path, params, 0, &OUTPUTS, res)) {
            if let Some(seam) = seam(&map) {
                panic!("{path}: {name}: {seam}");
            }
        }
    }
}

/// A thin part's setting: a derelict one is as clean and as smooth as a new one, but for its grain.
#[test]
fn without_marks_or_joints_wear_changes_only_the_grain() {
    let mut found = Vec::new();
    for path in graphs_in(&library()) {
        let maps = |wear: f32| {
            let mut params = json!({ "mark_m": 0, "wear": wear });
            if declaring("joints").contains(&path) {
                params["joints"] = json!(false);
            }
            let (params, res) = swatch(&path, params);
            bake(&path, params, 0, &["base_color", "normal"], res)
        };
        let (new, old) = (maps(0.0), maps(1.0));
        for (i, name) in ["base_color", "normal"].iter().enumerate() {
            let pairs = new[i].pixels().iter().zip(old[i].pixels());
            let apart = |(a, b): (&[f32; 4], &[f32; 4])| (a[0] - b[0]).abs();
            let moved = pairs.map(apart).sum::<f32>() / new[i].pixels().len() as f32;
            if moved > 0.01 {
                found.push(format!("{path}: {name} moves by {moved:.3}"));
            }
        }
    }
    assert!(found.is_empty(), "{}", found.join("\n"));
}

#[test]
fn without_marks_wear_leaves_paint_and_plate_relief_alone() {
    for m in ["metal_painted_worn", "paint_smooth", "steel_tread_plate"] {
        let path = format!("engine/textures/library/{m}.graph.json");
        let normal = |wear: f32| small(&path, json!({ "mark_m": 0, "wear": wear }), "normal");
        assert!(normal(0.0) == normal(1.0), "{m}: scratched without marks");
    }
}
