use std::collections::BTreeMap;

use rusty_core::project::{checkout, ContentRoots};
use rusty_snyder::runner::evaluate_many;

use super::super::file;
use super::*;

const SHIPPED: &str = "engine/materials/lived_in.style.json";

fn roots() -> ContentRoots {
    ContentRoots::new(checkout())
}

fn shipped() -> Style {
    file::read(SHIPPED, &roots()).unwrap()
}

fn made(style: &Style, surface: &str, part: Part) -> Made {
    let Some(Look::Graph(row)) = style.surfaces.get(surface) else {
        panic!("{surface} has a graph")
    };
    make(style, surface, row, &part).unwrap()
}

fn part(width: f32, pick: u32) -> Part {
    Part {
        width,
        strip: None,
        pick,
    }
}

fn walk(width: f32, start: f32) -> Part {
    let start = [Some(start), None];
    Part {
        strip: Some(Strip { width, start }),
        ..part(width, 0)
    }
}

/// `(texels a side, the graph's params)`.
fn asks(made: &Made) -> (u32, Value) {
    let recipe = made.asset.maps_recipe.as_ref().unwrap();
    let doc = serde_json::to_value(recipe).unwrap();
    (recipe.resolution, doc["nodes"][0]["params"].clone())
}

#[test]
fn a_thin_frame_has_no_chips_no_wear_and_no_joints() {
    let style = shipped();
    for surface in ["metal", "wood", "brick", "paint"] {
        let frame = made(&style, surface, part(0.07, 3));
        assert_eq!(frame.key, format!("lived_in.{surface}.fine.0"));
        let (size, params) = asks(&frame);
        assert_eq!(size, 512);
        assert_eq!(
            (&params["mark_m"], &params["wear"]),
            (&json!(0.0), &json!(0.0))
        );
        assert_eq!(params["tile_m"], json!(1.0));
        let jointed = params.get("joints").is_some_and(|j| j == &json!(true));
        assert!(!jointed, "{surface}");
    }
}

#[test]
fn the_width_decides_the_tile_the_marks_and_the_joints() {
    let style = shipped();
    let (size, wall) = asks(&made(&style, "brick", part(8.0, 2)));
    assert_eq!(size, 2048);
    assert_eq!(
        (&wall["tile_m"], &wall["mark_m"]),
        (&json!(4.0), &json!(0.1))
    );
    assert_eq!(
        (&wall["wear"], &wall["joints"]),
        (&json!(0.25), &json!(true))
    );
    let (size, sill) = asks(&made(&style, "stone", part(0.3, 2)));
    assert_eq!(size, 1024);
    assert_eq!(
        (&sill["tile_m"], &sill["mark_m"]),
        (&json!(2.0), &json!(0.025))
    );
    assert_eq!(
        (&sill["wear"], &sill["joints"]),
        (&json!(0.075), &json!(false))
    );
    // Three 0.4 m blocks fit from 1.2 m.
    for (width, blocks) in [(1.1, false), (1.3, true)] {
        let (_, stone) = asks(&made(&style, "stone", part(width, 0)));
        assert_eq!(stone["joints"], json!(blocks), "{width}");
    }
}

/// Two recipes under one key bake over each other's maps.
#[test]
fn a_key_names_one_material_and_its_maps_one_recipe() {
    let mut style = shipped();
    for texels_per_m in [512.0, 60.0] {
        style.texels_per_m = texels_per_m;
        let (mut assets, mut recipes) = (BTreeMap::new(), BTreeMap::new());
        let surfaces: Vec<String> = style.surfaces.keys().cloned().collect();
        for surface in surfaces.iter().filter(|s| *s != "glass") {
            for step in 1..100 {
                let width = step as f32 * 0.05;
                for part in [part(width, 1), walk(width, 0.0), walk(width, 0.7)] {
                    let Made {
                        key,
                        maps,
                        asset,
                        marks,
                    } = made(&style, surface, part);
                    let recipe = asset.maps_recipe.clone();
                    let named = recipes.entry(maps).or_insert_with(|| recipe.clone());
                    assert_eq!(*named, recipe, "{key} at {width} m");
                    let look = (asset, marks);
                    let named = assets.entry(key.clone()).or_insert_with(|| look.clone());
                    assert_eq!(*named, look, "{key} at {width} m");
                }
            }
        }
    }
    let [bare, blocks] = [1.1, 1.3].map(|w| made(&shipped(), "stone", part(w, 1)).key);
    assert_eq!(bare, "lived_in.stone.broad.1.plain");
    assert_eq!(blocks, "lived_in.stone.broad.1");
}

#[test]
fn a_slab_stays_in_the_sizes_its_graph_takes() {
    let mut style = shipped();
    let slab = |style: &Style, width: f32| {
        // Broad in the world, whatever its UVs say.
        let part = Part {
            width: 2.0,
            ..walk(width, 0.0)
        };
        let made = made(style, "sidewalk", part);
        load_recipe(made.asset.maps_recipe.as_ref().unwrap(), &roots()).unwrap();
        let (_, params) = asks(&made);
        (params["joints"] == json!(true)).then(|| params["slab_m"].as_f64().unwrap())
    };
    assert_eq!(slab(&style, 0.04), None);
    assert_eq!(slab(&style, 0.06), Some(0.06));
    assert_eq!(slab(&style, 0.0), None);
    let Some(Look::Graph(row)) = style.surfaces.get_mut("sidewalk") else {
        panic!("a sidewalk has a graph")
    };
    row.params.insert("slab_m".into(), json!(7.8));
    assert_eq!(
        slab(&style, 11.0),
        Some(5.5),
        "one slab of 11 m is too large"
    );
    assert_eq!(slab(&style, 8.0), Some(8.0));
}

#[test]
fn a_joint_under_two_texels_and_a_mark_under_two_are_left_out() {
    let mut style = shipped();
    style.texels_per_m = 128.0;
    let (size, wall) = asks(&made(&style, "brick", part(8.0, 0)));
    assert_eq!((size, &wall["joints"]), (512, &json!(false)));
    assert_eq!(wall["mark_m"], json!(0.1));
    // A unit under two texels goes too, whether or not its graph sizes the joint.
    if let Some(Look::Graph(row)) = style.surfaces.get_mut("wood") {
        row.params.insert("board_m".into(), json!(0.01));
    }
    let (_, boards) = asks(&made(&style, "wood", part(8.0, 0)));
    assert_eq!(boards["joints"], json!(false));
    style.texels_per_m = 16.0;
    let (size, wall) = asks(&made(&style, "metal", part(0.5, 0)));
    assert_eq!((size, &wall["mark_m"]), (256, &json!(0.025)));
}

#[test]
fn each_variant_takes_the_next_colour_and_its_own_seed() {
    let style = shipped();
    let walls: Vec<Made> = (0..5)
        .map(|i| made(&style, "brick", part(8.0, i)))
        .collect();
    let tints: Vec<Value> = walls.iter().map(|w| asks(w).1["tint"].clone()).collect();
    assert_eq!(tints[..4], ["#8e4a35", "#7a3f2c", "#9a6248", "#6b4a3e"]);
    assert_eq!((&walls[4].key, &tints[4]), (&walls[0].key, &tints[0]));
    let seed = |m: &Made| {
        let doc = serde_json::to_value(&m.asset.maps_recipe).unwrap();
        doc["nodes"][0]["seed"].as_u64()
    };
    assert_ne!(seed(&walls[0]), seed(&walls[1]));
    assert_eq!(
        made(&style, "asphalt", part(8.0, 3)).key,
        "lived_in.asphalt.broad.1"
    );
}

#[test]
fn slabs_fit_the_strip_and_start_at_its_edge() {
    let style = shipped();
    for (width, slab, tile) in [(4.0, 1.3333, 3.9999), (3.0, 1.5, 4.5), (2.2, 2.2, 4.4)] {
        let (_, params) = asks(&made(&style, "sidewalk", walk(width, 0.0)));
        assert_eq!(params["slab_m"], json!(slab), "{width}");
        assert_eq!(params["tile_m"], json!(tile), "{width}");
        assert_eq!(params["joints"], json!(true));
    }
    let centred = made(&style, "sidewalk", walk(3.0, -2.0));
    assert_eq!(centred.maps, "lived_in.sidewalk.broad.0.15000");
    assert_eq!(centred.key, "lived_in.sidewalk.broad.0.15000.u10000");
}

#[test]
fn a_joint_meets_both_edges_of_a_walk_whichever_way_it_runs() {
    let style = shipped();
    for (axis, width, low) in [(0, 3.0, -2.0), (1, 3.0, -2.0), (1, 4.0, 0.0), (0, 4.0, 0.7)] {
        let mut start = [None; 2];
        start[axis] = Some(low);
        let strip = Some(Strip { width, start });
        let walk = made(
            &style,
            "sidewalk",
            Part {
                strip,
                ..part(width, 0)
            },
        );
        // What the renderer lays the map by.
        let st = rusty_scene::rules::material::uv_st(&walk.asset);
        for edge in [low, low + width] {
            let slabs = (edge * st[axis] + st[axis + 2]) * 3.0;
            let off = (slabs - slabs.round()).abs();
            assert!(off < 2e-3, "axis {axis}, edge {edge}: {slabs}");
        }
    }
}

/// The offset above lines a slab up only if the graph lays its first joint at 0.
#[test]
fn a_paving_tile_starts_on_a_joint() {
    let mut style = shipped();
    style.texels_per_m = 113.0;
    let made = made(&style, "sidewalk", walk(3.0, 0.0));
    let mut recipe = made.asset.maps_recipe.unwrap();
    let mut doc = serde_json::to_value(&recipe).unwrap();
    doc["nodes"][0]["params"]["joints"] = json!(true);
    doc["nodes"][0]["params"]["joint_m"] = json!(0.04);
    doc["outputs"] = json!({ "height": "m.height" });
    recipe = serde_json::from_value(doc).unwrap();
    let loaded = load_recipe(&recipe, &roots()).unwrap();
    let height = evaluate_many(
        &loaded.recipe,
        &loaded.sources,
        &[&loaded.recipe.outputs["height"]],
    );
    let height = &height.unwrap()[0];
    let size = height.width();
    let mean = |at: u32, down: bool| {
        let texel = |i: u32| match down {
            true => height.get_wrapped(at.into(), i.into())[0],
            false => height.get_wrapped(i.into(), at.into())[0],
        };
        (0..size).map(texel).sum::<f32>() / size as f32
    };
    for slab in 0..3 {
        let (joint, face) = (slab * size / 3, slab * size / 3 + size / 6);
        for down in [true, false] {
            assert!(
                mean(joint, down) < mean(face, down) - 0.2,
                "slab {slab}, {down}"
            );
        }
    }
}
