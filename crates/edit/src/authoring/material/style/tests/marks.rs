use rusty_asset::MapRef;
use rusty_components::DetailLayer;
use rusty_scene::{MaterialAsset, Scene};
use serde_json::json;

use super::fixture::{exists, place, said, worn, Project};
use crate::authoring::material::set_detail_map;

fn map(asset: &MaterialAsset) -> Option<String> {
    let layer = asset.detail.as_ref()?;
    layer.map.as_ref().map(MapRef::to_string)
}

/// A brick wall and a small one, their style at `wear` and `row`'s extra keys.
fn street(name: &str, wear: f64, row: &str) -> (Project, Scene, u32, u32) {
    let project = Project::new(name);
    style(&project, wear, row);
    let wall = (said("wall", "brick"), [6.0, 5.0]);
    let sill = (said("sill", "brick"), [0.5, 5.0]);
    let path = project.model("street", &[wall, sill]);
    let mut scene = Scene::new();
    let (root, body) = place(&mut scene, &path);
    (project, scene, root, body)
}

/// Its graph takes no `wear`, so a change of it leaves the recipe as it was.
fn style(project: &Project, wear: f64, row: &str) {
    let graph = r##"{ "resolution": 8, "params": { "tile_m": { "type": "number", "default": 1 } },
        "nodes": [{ "id": "c", "op": "constant", "color": "#808080" }] }"##;
    project.write("bare.graph.json", graph);
    let text = format!(
        r#"{{ "wear": {wear}, "texels_per_m": 16, "surfaces": {{
            "brick": {{ "graph": "bare.graph.json", "variants": 1 {row} }} }} }}"#
    );
    project.write("worn.style.json", &text);
}

#[test]
fn a_broad_part_wears_its_familys_marks_every_17_m_shifted_by_place() {
    let (project, mut scene, root, body) = street("marks", 0.25, "");
    let applied = project.apply(&mut scene, root, "worn").unwrap();
    assert!(applied.baked.contains(&"worn.marks.wall".to_string()));
    let [wall, sill] = [0, 1].map(|i| worn(&scene, body)[i].clone());
    let layer = scene.materials[&wall].detail.clone().unwrap();
    let file = map(&scene.materials[&wall]).unwrap();
    assert!(file.ends_with("/worn.marks.wall_detail.png"), "{file}");
    assert!(exists(&project.maps(), "worn.marks.wall_detail.png"));
    // Repeats a metre: the main maps' times the layer's.
    let repeat = layer.tiling[0] * scene.materials[&wall].tiling[0];
    assert!((repeat - 1.0 / 17.0).abs() < 1e-6, "{repeat}");
    assert!(layer.shift_per_object);
    assert!(layer.albedo_scale > 0.0 && layer.albedo_scale < 1.0);
    assert_eq!(layer.normal_scale, 0.0);
    assert_eq!(scene.materials[&sill].detail, None, "a small part");
    let again = project.apply(&mut scene, root, "worn").unwrap();
    assert_eq!((again.baked.len(), again.reused), (0, 3));
}

#[test]
fn a_style_without_wear_or_a_row_without_marks_has_no_layer() {
    for (name, wear, row) in [("new", 0.0, ""), ("clean", 0.5, r#", "marks": "none""#)] {
        let (project, mut scene, root, body) = street(name, wear, row);
        let applied = project.apply(&mut scene, root, "worn").unwrap();
        assert_eq!(scene.materials[&worn(&scene, body)[0]].detail, None);
        assert_eq!(applied.baked.len(), 2, "{name}: {:?}", applied.baked);
    }
}

#[test]
fn a_family_comes_from_the_row_the_faces_and_the_metal() {
    let project = Project::new("family");
    let graph = std::fs::read_to_string(project.root.join("flat.graph.json")).unwrap();
    let metal = graph.replace(
        "\"nodes\"",
        "\"outputs\": { \"metallic\": \"c\" }, \"nodes\"",
    );
    project.write("metal.graph.json", &metal);
    let style = json!({ "wear": 1, "texels_per_m": 16, "surfaces": {
        "wall": { "graph": "flat.graph.json" },
        "floor": { "graph": "flat.graph.json", "faces": "floor" },
        "door": { "graph": "metal.graph.json" },
        "roof": { "graph": "metal.graph.json", "marks": "ground" } } });
    project.write("all.style.json", &style.to_string());
    let faces = ["wall", "floor", "door", "roof"].map(|s| (said(s, s), [6.0, 5.0]));
    let path = project.model("all", &faces);
    let mut scene = Scene::new();
    let (root, body) = place(&mut scene, &path);
    project.apply(&mut scene, root, "all").unwrap();
    let families = worn(&scene, body).into_iter().map(|key| {
        let file = map(&scene.materials[&key]).unwrap();
        let name = file.strip_suffix("_detail.png").unwrap();
        name.rsplit('.').next().unwrap().to_string()
    });
    let families: Vec<String> = families.collect();
    assert_eq!(families, ["wall", "ground", "metal", "ground"]);
}

#[test]
fn a_material_already_made_gets_the_layer_and_keeps_one_changed_by_hand() {
    let (project, mut scene, root, body) = street("made", 0.5, "");
    project.apply(&mut scene, root, "worn").unwrap();
    let key = worn(&scene, body)[0].clone();
    let apply = |scene: &mut Scene, wear, row| {
        style(&project, wear, row);
        project.apply(scene, root, "worn").unwrap();
        scene.materials[&key].detail.clone()
    };
    // Made before there was a layer.
    let whole = scene.materials[&key].detail.clone();
    scene.materials.get_mut(&key).unwrap().detail = None;
    assert_eq!(apply(&mut scene, 0.5, ""), whole);

    let faint = DetailLayer {
        albedo_scale: 0.1,
        ..whole.clone().unwrap()
    };
    scene.materials.get_mut(&key).unwrap().detail = Some(faint.clone());
    assert_eq!(apply(&mut scene, 0.5, ""), Some(faint), "a scale by hand");
    let ground = apply(&mut scene, 0.5, r#", "marks": "ground""#).unwrap();
    assert_ne!(ground.map, whole.unwrap().map, "the style's other family");
    assert_eq!(apply(&mut scene, 0.0, ""), None, "no wear, no marks");

    set_detail_map(&mut scene.materials, &key, Some("mine.png".into()));
    let mine = scene.materials[&key].detail.clone();
    assert_eq!(apply(&mut scene, 0.5, ""), mine, "a map by hand");
    set_detail_map(&mut scene.materials, &key, None);
    let cleared = scene.materials[&key].detail.clone();
    assert_eq!(apply(&mut scene, 0.5, ""), cleared, "cleared by hand");
}
