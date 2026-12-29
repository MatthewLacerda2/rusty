use serde_json::{json, Value};

use super::refuse_tests::{expand_err, instancing};
use super::tests::{graphs, recipe};
use super::*;

/// Bricks laid by their size in metres, and an instance reading a size as a tile fraction.
fn wall() -> Value {
    json!({
        "resolution": 8,
        "params": {
            "tile_m": { "type": "number", "default": 4, "min": 0.1 },
            "brick_m": { "type": "number", "default": 0.2, "min": 0.01 },
            "joints": { "type": "bool", "default": true },
            "name": { "type": "text", "default": "x" }
        },
        "nodes": [
            { "id": "lay", "op": "brick", "rows": 2, "cols": { "calc": "round(tile_m / brick_m)" },
              "mortar": { "calc": "joints * 0.01 / brick_m" } },
            { "id": "soft", "op": "graph", "path": "soft.graph.json",
              "params": { "r": { "calc": "0.02 / tile_m" } }, "inputs": ["lay"] }
        ]
    })
}

fn entries(wall: Value) -> [(&'static str, Value); 2] {
    let soft = json!({ "resolution": 8, "inputs": ["i"],
        "params": { "r": { "type": "number", "default": 0.1 } },
        "nodes": [{ "id": "b", "op": "blur", "radius": { "param": "r" }, "inputs": ["i"] }] });
    [("wall.graph.json", wall), ("soft.graph.json", soft)]
}

fn laid(params: Value) -> Vec<Value> {
    let doc = instancing("wall.graph.json", params, &[]);
    let flat = expand(&recipe(doc), &graphs(&entries(wall()))).unwrap();
    let nodes = flat.recipe.nodes.iter().skip(1);
    nodes.map(|n| serde_json::to_value(n).unwrap()).collect()
}

fn near(value: &Value, want: f64) {
    let got = value.as_f64().unwrap();
    assert!((got - want).abs() < 1e-6, "{got}, want {want}");
}

#[test]
fn a_calc_reads_the_instances_params_in_a_node_and_in_a_nested_instance() {
    let at = laid(json!({}));
    near(&at[0]["cols"], 20.0);
    near(&at[0]["mortar"], 0.05);
    near(&at[1]["radius"], 0.005);
    let at = laid(json!({ "tile_m": 1, "brick_m": 0.25, "joints": false }));
    near(&at[0]["cols"], 4.0);
    near(&at[0]["mortar"], 0.0);
    near(&at[1]["radius"], 0.02);
}

#[test]
fn a_whole_result_fills_an_integer() {
    let doc = json!({ "resolution": 8, "params": { "n": { "type": "number", "default": 1.5 } },
        "nodes": [{ "id": "w", "op": "white_noise", "seed": { "calc": "n * 2" } }] });
    let flat = expand(&recipe(doc), &Graphs::new()).unwrap().recipe;
    let node = serde_json::to_value(&flat.nodes[0]).unwrap();
    assert_eq!(node["seed"], json!(3));
}

#[test]
fn a_calc_clamped_to_a_params_limit_is_inside_it() {
    let mut doc = wall();
    doc["nodes"][1]["params"]["r"] = json!({ "calc": "clamp(tile_m, 0, 0.1)" });
    let mut files = entries(doc);
    files[1].1["params"]["r"] = json!({ "type": "number", "default": 0.05, "max": 0.1 });
    let instance = recipe(instancing("wall.graph.json", json!({}), &[]));
    let flat = expand(&instance, &graphs(&files)).unwrap().recipe;
    near(
        &serde_json::to_value(&flat.nodes[2]).unwrap()["radius"],
        0.1,
    );
}

#[test]
fn a_calc_is_written_back_as_it_was() {
    let read = recipe(wall());
    let text = read.to_json().unwrap();
    assert!(
        text.contains(r#""calc": "round(tile_m / brick_m)""#),
        "{text}"
    );
    assert_eq!(recipe(serde_json::from_str(&text).unwrap()), read);
}

#[test]
fn a_calc_that_gives_no_number_is_refused_by_node_and_key() {
    let cases = [
        ("tile / 2", "unknown name \"tile\" at column 1"),
        ("name * 2", "unknown name \"name\""),
        ("u * 2", "unknown name \"u\""),
        ("k1", "unknown name \"k1\""),
        ("tile_m *", "ends early"),
        ("exp(1000)", "not a finite number"),
    ];
    for (formula, why) in cases {
        let mut doc = wall();
        doc["nodes"][0]["cols"] = json!({ "calc": formula });
        let err = serde_json::from_value::<TextureRecipe>(doc).unwrap_err();
        let err = err.to_string();
        assert!(
            err.contains(why) && err.contains("node \"lay\": cols = "),
            "{formula}: {err}"
        );
    }
    // Finite at the defaults, not at what the instance passes.
    let mut doc = wall();
    doc["nodes"][0]["cols"] = json!({ "calc": "exp(tile_m)" });
    let params = json!({ "tile_m": 1000 });
    let err = expand_err(instancing("wall.graph.json", params, &[]), &entries(doc));
    assert!(
        err.contains("node \"w/lay\": cols = ") && err.contains("(in wall.graph.json)"),
        "{err}"
    );
}
