//! Several loaded scenes: a library entry made after the join belongs to the scene that uses
//! it, saved or not, and a document is found however its path is spelled.

use super::super::tests::{files, open};
use super::super::{member_data, save_all, unload};
use rusty_scene::{MaterialAsset, MaterialComponent};

fn materials(path: &str) -> Vec<String> {
    let data = rusty_scene::read_scene_file(path).unwrap();
    data.materials.keys().cloned().collect()
}

/// `base` and `level` open, the level's door wearing a `Glass` made after the join.
fn glass_door(dir: &std::path::Path) -> (rusty_scene::Scene, String, String) {
    let (base, level) = files(dir);
    let mut scene = open(&base, &level);
    scene
        .materials
        .insert("Glass".into(), MaterialAsset::default());
    let door = scene.find_entity_by_name("Door").unwrap();
    let glass = Some(MaterialComponent::new("Glass"));
    scene.world.set_material(door, glass);
    (scene, base, level)
}

#[test]
fn a_material_made_after_the_join_is_saved_only_into_the_scene_using_it() {
    let dir = rusty_test_support::temp::dir();
    let (mut scene, base, level) = glass_door(&dir);
    save_all(&scene, Some(&base)).unwrap();
    assert_eq!(
        materials(&base),
        ["Paint"],
        "the active base takes no orphan"
    );
    assert!(materials(&level).contains(&"Glass".to_string()));
    let handle = scene.loaded.handle_of(&level).unwrap();
    unload(&mut scene, handle).unwrap();
    assert!(
        !scene.materials.contains_key("Glass"),
        "it left with the level"
    );
    save_all(&scene, Some(&base)).unwrap();
    assert_eq!(materials(&base), ["Paint"]);
}

#[test]
fn an_unsaved_material_leaves_with_the_scene_that_uses_it() {
    let dir = rusty_test_support::temp::dir();
    let (mut scene, base, level) = glass_door(&dir);
    let handle = scene.loaded.handle_of(&level).unwrap();
    unload(&mut scene, handle).unwrap();
    assert!(!scene.materials.contains_key("Glass"));
    save_all(&scene, Some(&base)).unwrap();
    assert_eq!(materials(&base), ["Paint"]);
}

#[test]
fn a_loaded_scenes_document_is_found_however_its_path_is_spelled() {
    let dir = rusty_test_support::temp::dir();
    let (base, level) = files(&dir);
    let scene = open(&base, &level);
    let spelled = level.replace("level.scene", "./level.scene");
    assert_ne!(spelled, level);
    let data = member_data(&scene, &spelled).expect("the level's document");
    assert!(data.entities.iter().any(|e| e.name == "Door"));
}
