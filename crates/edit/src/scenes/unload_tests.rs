//! Several loaded scenes: an edit-mode unload takes its library with it, a bake is refused,
//! and a save finds a loaded file however its path is spelled.

use super::super::tests::{files, open};
use super::super::{loaded_at, save_all, save_as};
use super::unload;
use crate::has_unsaved_edits;

fn materials(path: &str) -> Vec<String> {
    let data = rusty_scene::read_scene_file(path).unwrap();
    data.materials.keys().cloned().collect()
}

#[test]
fn an_edit_mode_unload_leaves_nothing_of_its_scene_for_the_next_save() {
    let dir = rusty_test_support::temp::dir();
    let (base, level) = files(&dir);
    let mut scene = open(&base, &level);
    assert!(
        scene.materials.contains_key("Paint (1)"),
        "the join renamed it"
    );
    let handle = scene.loaded.handle_of(&level).unwrap();
    unload(&mut scene, handle).unwrap();
    assert!(!scene.materials.contains_key("Paint (1)"));
    assert!(
        scene.materials.contains_key("Paint"),
        "the base's own stays"
    );
    assert_eq!(
        scene.disk_text_at(&level),
        None,
        "the file is no longer loaded"
    );
    save_all(&scene, Some(&base)).unwrap();
    assert_eq!(materials(&base), ["Paint"]);
}

#[test]
fn a_material_a_staying_entity_uses_stays_after_its_scene_unloads() {
    let dir = rusty_test_support::temp::dir();
    let (base, level) = files(&dir);
    let mut scene = open(&base, &level);
    let frame = scene.find_entity_by_name("Frame").unwrap();
    let base_handle = scene.loaded.handle_of(&base).unwrap();
    let level_handle = scene.loaded.handle_of(&level).unwrap();
    scene.move_to_scene(frame, base_handle).unwrap();
    unload(&mut scene, level_handle).unwrap();
    assert!(
        scene.materials.contains_key("Paint (1)"),
        "the moved frame wears it"
    );
}

#[test]
fn generate_lighting_with_several_loaded_is_refused_and_no_file_changes() {
    let dir = rusty_test_support::temp::dir();
    let (base, level) = files(&dir);
    let scene = open(&base, &level);
    let before = [&base, &level].map(|p| std::fs::read_to_string(p).unwrap());
    let refused = crate::save_lighting(&scene, &base).unwrap_err();
    assert!(
        refused.contains("several scenes") && refused.contains(&level),
        "{refused}"
    );
    let after = [&base, &level].map(|p| std::fs::read_to_string(p).unwrap());
    assert_eq!(before, after);
    assert!(!has_unsaved_edits(&scene, &base) && !has_unsaved_edits(&scene, &level));
}

#[test]
fn save_as_a_loaded_file_spelled_another_way_saves_that_scene() {
    let dir = rusty_test_support::temp::dir();
    let (base, level) = files(&dir);
    let mut scene = open(&base, &level);
    let door = scene.find_entity_by_name("Door").unwrap();
    scene.world.set_name(door, "Gate".into());
    let spelled = level.replace("level.scene", "./level.scene");
    assert_ne!(spelled, level);
    assert_eq!(
        loaded_at(&scene, &spelled).map(|(_, p)| p),
        Some(level.clone())
    );
    assert_eq!(save_as(&mut scene, &spelled).unwrap(), level);
    let data = rusty_scene::read_scene_file(&level).unwrap();
    assert!(data.entities.iter().any(|e| e.name == "Gate"));
    let paths: Vec<_> = scene.loaded.paths(None).into_iter().flatten().collect();
    assert_eq!(
        paths,
        [base.clone(), level.clone()],
        "one entry per file, the active kept"
    );
    assert!(!has_unsaved_edits(&scene, &level));
}
