//! What a backup keeps: each open scene with unsaved edits, as it would save.

use super::tests::{files, open};
use super::unsaved_documents;
use crate::save_to_file;
use rusty_scene::{Scene, SceneData};

fn named(data: &SceneData, name: &str) -> bool {
    data.entities.iter().any(|e| e.name == name)
}

#[test]
fn a_lone_scene_is_listed_until_saved_and_again_once_edited() {
    let dir = rusty_test_support::temp::dir();
    let mut scene = Scene::new();
    scene.add_entity("Crate".into());
    let untitled = unsaved_documents(&scene, None, true);
    assert_eq!(untitled.len(), 1, "a never-saved scene is unsaved");
    assert!(untitled[0].0.is_none() && named(&untitled[0].1, "Crate"));
    let path = dir.join("a.scene").to_string_lossy().into_owned();
    save_to_file(&scene, &path).unwrap();
    assert!(unsaved_documents(&scene, Some(&path), true).is_empty());
    let taken = unsaved_documents(&scene, Some(&path), false);
    assert_eq!(
        taken.len(),
        1,
        "unchecked, a lone scene is taken as unsaved"
    );
    scene.add_entity("Barrel".into());
    let edited = unsaved_documents(&scene, Some(&path), true);
    assert_eq!(edited.len(), 1);
    assert_eq!(edited[0].0.as_deref(), Some(path.as_str()));
    assert!(named(&edited[0].1, "Barrel"), "the live scene's");
}

#[test]
fn of_several_loaded_scenes_only_the_edited_one_is_listed() {
    let dir = rusty_test_support::temp::dir();
    let (base, level) = files(&dir);
    let mut scene = open(&base, &level);
    assert!(unsaved_documents(&scene, Some(&base), false).is_empty());
    let door = scene.find_entity_by_name("Door").unwrap();
    scene.world.set_name(door, "Gate".into());
    let listed = unsaved_documents(&scene, Some(&base), false);
    assert_eq!(listed.len(), 1, "only the edited scene");
    assert_eq!(listed[0].0.as_deref(), Some(level.as_str()));
    assert!(named(&listed[0].1, "Gate") && !named(&listed[0].1, "Player"));
}
