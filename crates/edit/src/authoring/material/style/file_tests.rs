use std::path::PathBuf;

use super::*;

fn project(name: &str) -> PathBuf {
    let root = rusty_test_support::temp::dir().join(format!("style_file_{name}"));
    std::fs::create_dir_all(&root).unwrap();
    root
}

fn refused(name: &str, text: &str) -> String {
    let root = project(name);
    std::fs::write(root.join("bad.style.json"), text).unwrap();
    let read = read("bad.style.json", &ContentRoots::new(&root));
    read.err().expect("refused")
}

#[test]
fn every_fault_is_named_at_once_with_its_key() {
    let brick = "engine/textures/library/brick_wall.graph.json";
    let text = format!(
        r##"{{
        "wear": 2, "sede": 1, "seed": -1, "texels_per_m": 0,
        "names": {{ "Old_facade": "marble" }},
        "surfaces": {{
            "a.b": "keep",
            "gone": {{ "graph": "assets/gone.graph.json" }},
            "bare": {{ "faces": "wall" }},
            "typo": "keeep",
            "brick": {{ "graph": "{brick}", "faces": "roof", "tint": "#fff",
                "units": ["brick_w", "wear"], "fit": true, "variants": 0,
                "colors": ["red"], "params": {{ "tile_m": 2, "brick_w_m": -1, "age": 1 }} }},
            "road": {{ "graph": "engine/textures/library/asphalt.graph.json",
                "colors": ["#112233"], "units": ["stone_m"], "marks": "sky" }}
        }} }}"##
    );
    let err = refused("faults", &text);
    for key in [
        "wear: ",
        "sede: unknown key",
        "seed: ",
        "texels_per_m: ",
        "names.Old_facade: \"marble\"",
        "surfaces.a.b: ",
        "surfaces.gone.graph: ",
        "surfaces.bare.graph: ",
        "surfaces.typo: ",
        "surfaces.brick.tint: unknown key",
        "surfaces.brick.faces: ",
        "surfaces.brick.units: \"brick_w\"",
        "surfaces.brick.fit: ",
        "surfaces.brick.variants: ",
        "surfaces.brick.colors: \"red\"",
        "surfaces.brick.params.tile_m: ",
        "surfaces.brick.params.brick_w_m: ",
        "surfaces.brick.params.age: ",
        "surfaces.road.colors: ",
        "surfaces.road.units: ",
        "surfaces.road.marks: is wall, ground, metal or none",
    ] {
        assert!(err.contains(&format!("\n  {key}")), "{key} in {err}");
    }
}

#[test]
fn a_file_that_is_no_style_is_refused() {
    for text in ["{ \"wear\": 0.2, \"surf", "[]", "{ \"wear\": 0.2 }", ""] {
        let err = refused("broken", text);
        assert!(err.contains("bad.style.json"), "{err}");
    }
    let roots = ContentRoots::new(&project("names"));
    let refusal = |path: &str| read(path, &roots).err().expect("refused");
    assert!(!refusal("gone.style.json").contains("a style is a"));
    for path in ["a b.style.json", ".style.json", "brick.json"] {
        assert!(refusal(path).contains("a style is a"), "{path}");
    }
}

#[test]
fn a_graph_that_cannot_bake_is_a_fault_of_the_file() {
    let root = project("unbakeable");
    let graph = r#"{ "resolution": 8, "params": { "tile_m": { "type": "number", "default": 1 } },
        "nodes": [{ "id": "n", "op": "invert", "inputs": ["nowhere"] }] }"#;
    std::fs::write(root.join("n.graph.json"), graph).unwrap();
    let text = r#"{ "wear": 0, "surfaces": { "mud": { "graph": "n.graph.json" } } }"#;
    let err = refused("unbakeable", text);
    assert!(
        err.contains("surfaces.mud: ") && err.contains("nowhere"),
        "{err}"
    );
}

#[test]
fn a_fitted_unit_is_tried_at_the_smallest_size_its_graph_says_it_takes() {
    let root = project("small_unit");
    let graph = r#"{ "resolution": 8, "params": {
            "tile_m": { "type": "number", "default": 1 },
            "joints": { "type": "bool", "default": true },
            "slab_m": { "type": "number", "default": 1.5, "min": 0.01 } },
        "nodes": [{ "id": "n", "op": "graph",
            "path": "engine/textures/library/parts/joints.graph.json",
            "params": { "cols": { "calc": "100 / slab_m" } } }] }"#;
    std::fs::write(root.join("s.graph.json"), graph).unwrap();
    let text = r#"{ "wear": 0, "surfaces": { "walk": { "graph": "s.graph.json",
        "faces": "floor", "units": ["slab_m"], "fit": true } } }"#;
    let err = refused("small_unit", text);
    assert!(
        err.contains("surfaces.walk: ") && err.contains("cols"),
        "{err}"
    );
}
