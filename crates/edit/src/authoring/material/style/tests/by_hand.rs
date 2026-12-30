use rusty_scene::{MaterialAsset, Scene};

use super::fixture::{place, said, worn, Project};
use crate::authoring::material::set_slot;
use crate::extract_prefab;
use crate::prefab::instantiate_prefab;
use crate::rehydrate::{reimport_model, Rig};
use crate::serialize::{apply_scene_data, to_scene_data};

fn reload(scene: &Scene) -> Scene {
    let mut loaded = Scene::new();
    apply_scene_data(&mut loaded, to_scene_data(scene));
    loaded
}

#[test]
fn a_slot_set_by_hand_is_kept_through_a_save_a_load_and_a_reimport() {
    let project = Project::new("by_hand");
    let path = project.house("house");
    let mut scene = Scene::new();
    let (root, body) = place(&mut scene, &path);
    for name in ["mine", "frame", "wall"] {
        scene
            .materials
            .insert(name.into(), MaterialAsset::default());
    }
    let set = |scene: &mut Scene, slot, key: &str| {
        set_slot(&mut scene.world, &scene.materials, body, slot, key).unwrap();
    };
    set(&mut scene, 1, "mine");
    let applied = project.apply(&mut scene, root, "old").unwrap();
    assert_eq!((applied.slots, applied.kept), (1, 1));

    // One a style set, then pointed elsewhere, is by hand from then on.
    let wall = worn(&scene, body)[0].clone();
    set(&mut scene, 0, "mine");
    let mut scene = reload(&scene);
    assert!(reimport_model(&mut scene, &path, Rig::Rebuild) > 0);
    let applied = project.apply(&mut scene, root, "new").unwrap();
    assert_eq!((applied.slots, applied.kept), (0, 2));
    assert_eq!(worn(&scene, body), ["mine", "mine", "pane"]);

    // Another of the model's own materials is a choice too, its own is none.
    set(&mut scene, 0, "frame");
    set(&mut scene, 1, "frame");
    project.apply(&mut scene, root, "old").unwrap();
    assert_eq!(worn(&scene, body), ["frame", "old.metal.fine.0", "pane"]);
    set(&mut scene, 0, "wall");
    project.apply(&mut scene, root, "old").unwrap();
    assert_eq!(worn(&scene, body)[0], wall);
}

#[test]
fn a_slot_a_style_set_is_known_after_a_load_a_prefab_and_a_reimport() {
    let project = Project::new("set_by_style");
    let path = project.house("house");
    let mut scene = Scene::new();
    let (root, body) = place(&mut scene, &path);
    project.apply(&mut scene, root, "old").unwrap();
    let mut scene = reload(&scene);
    reimport_model(&mut scene, &path, Rig::Rebuild);
    project.apply(&mut scene, root, "new").unwrap();
    let keys = worn(&scene, body);
    assert!(keys[..2].iter().all(|k| k.starts_with("new.")), "{keys:?}");

    // Stamped where the name holds something else, its copy is renamed.
    let prefab = extract_prefab(&scene, root).unwrap();
    let mut other = Scene::new();
    let changed = MaterialAsset {
        roughness: 0.1,
        ..MaterialAsset::default()
    };
    other.materials.insert("new.metal.fine.0".into(), changed);
    let copy = instantiate_prefab(&mut other, &prefab, None);
    let mut all = other.world.self_and_descendants(copy);
    let body = all.find(|&id| other.world.has_mesh(id)).unwrap();
    drop(all);
    assert_eq!(worn(&other, body)[1], "new.metal.fine.0 (1)");
    let applied = project.apply(&mut other, copy, "old").unwrap();
    assert_eq!((applied.slots, applied.kept), (2, 0));
}

#[test]
fn a_slot_whose_material_the_model_file_renamed_is_still_the_styles() {
    let project = Project::new("renamed");
    let house = |name| project.model("house", &[(said(name, "brick"), [6.0, 5.0])]);
    let path = house("wall");
    let mut scene = Scene::new();
    let (root, body) = place(&mut scene, &path);
    house("wall_brick");
    assert!(reimport_model(&mut scene, &path, Rig::Rebuild) > 0);
    assert_eq!(worn(&scene, body), ["wall"]);

    let applied = project.apply(&mut scene, root, "old").unwrap();
    assert_eq!((applied.slots, applied.kept), (1, 0));
    assert!(worn(&scene, body)[0].starts_with("old.brick."));
}
