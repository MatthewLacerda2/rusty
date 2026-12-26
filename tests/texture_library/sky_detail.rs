//! What a sky keeps as it is looked at closer: a horizon with no line across it, and the same
//! stars at every bake size.

use rusty::snyder::evaluate;
use serde_json::{json, Value};

use super::library;
use super::skies::{bake_at, skies};

/// The largest mean step between two rows of a 512 wide sky, near the horizon.
const STEP: f32 = 0.04;

#[test]
fn a_day_sky_has_no_line_across_its_horizon() {
    let (w, h) = (512_u32, 256_u32);
    for path in skies().iter().filter(|p| !p.contains("night")) {
        let sky = bake_at(path, json!({ "cloud_cover": 0.0, "high_cloud": 0.0 }), 0, w);
        // The mean step between two rows, over the 2° above the horizon and the one below.
        for y in (h / 2 - 3)..(h / 2) {
            let step = (0..w as i64)
                .map(|x| {
                    let (a, b) = (
                        sky.get_wrapped(x, y as i64),
                        sky.get_wrapped(x, y as i64 + 1),
                    );
                    (0..3).map(|c| (a[c] - b[c]).abs()).fold(0.0, f32::max)
                })
                .sum::<f32>()
                / w as f32;
            assert!(step < STEP, "{path}: a step of {step} under row {y}");
        }
    }
}

#[test]
fn the_night_sky_salts_its_stars_the_same_at_every_bake_size() {
    let file = library().join("skies/sky_night.graph.json");
    let graph: Value = serde_json::from_slice(&std::fs::read(file).expect("the night sky"))
        .expect("the night sky parses");
    // Every star hash reads `salt`, so it and what feeds it are the whole of which stars show.
    let nodes: Vec<&Value> = graph["nodes"]
        .as_array()
        .expect("its nodes")
        .iter()
        .filter(|n| n["id"].as_str().is_some_and(|id| id.starts_with("salt")))
        .collect();
    let salt = |width: u32| {
        let recipe = json!({ "size": [width, width / 2], "nodes": nodes, "output": "salt" });
        let recipe = serde_json::from_value(recipe).expect("the salt parses");
        // The top left pixel: every star is above the horizon.
        evaluate(&recipe).expect("the salt bakes").get_wrapped(0, 0)[0]
    };
    let small = salt(64);
    for width in [256, 1024, 4096] {
        assert_eq!(small, salt(width), "the salt at {width} wide");
    }
}
