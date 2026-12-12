//! What a backup keeps: each open scene with unsaved edits, byte for byte as it would save, read
//! off the World for the cost of what changed since the last backup.

use super::{write_data, Gather};
use crate::save_to_file;
use crate::scenes::tests::{files, open};
use rusty_ecs::Refreshed;
use rusty_scene::{Scene, SceneData};

fn named(data: &SceneData, name: &str) -> bool {
    data.entities.iter().any(|e| e.name == name)
}

fn gathered(
    gather: &mut Gather,
    scene: &Scene,
    path: Option<&str>,
) -> Vec<(Option<String>, SceneData)> {
    let pending = gather.unsaved(scene, path, true);
    pending
        .into_iter()
        .map(|p| (p.scene.clone(), p.finish()))
        .collect()
}

#[test]
fn a_lone_scene_is_listed_until_saved_and_again_once_edited() {
    let dir = rusty_test_support::temp::dir();
    let mut gather = Gather::default();
    let mut scene = Scene::new();
    scene.add_entity("Crate".into());
    let untitled = gathered(&mut gather, &scene, None);
    assert_eq!(untitled.len(), 1, "a never-saved scene is unsaved");
    assert!(untitled[0].0.is_none() && named(&untitled[0].1, "Crate"));
    let path = dir.join("a.scene").to_string_lossy().into_owned();
    save_to_file(&scene, &path).unwrap();
    assert!(gathered(&mut gather, &scene, Some(&path)).is_empty());
    let taken = gather.unsaved(&scene, Some(&path), false);
    assert_eq!(
        taken.len(),
        1,
        "unchecked, a lone scene is taken as unsaved"
    );
    scene.add_entity("Barrel".into());
    let edited = gathered(&mut gather, &scene, Some(&path));
    assert_eq!(edited.len(), 1);
    assert_eq!(edited[0].0.as_deref(), Some(path.as_str()));
    assert!(named(&edited[0].1, "Barrel"), "the live scene's");
}

#[test]
fn a_backup_is_byte_identical_to_a_save_of_the_same_state() {
    let dir = rusty_test_support::temp::dir();
    let backups = dir.join("backups");
    let mut gather = Gather::default();
    let (mut scene, mut ids) = (Scene::new(), Vec::new());
    for i in 0..20 {
        ids.push(scene.add_entity(format!("e{i}")));
    }
    let child = scene.add_entity("child".into());
    let _ = scene.set_parent(child, Some(ids[0]));
    let saved = dir.join("a.scene").to_string_lossy().into_owned();
    for round in 0..3 {
        scene.world.transform_mut(ids[round]).unwrap().position.y = round as f32 + 0.5;
        scene.world.despawn(ids[10 + round]);
        scene.fog.density += 0.25;
        let pending = gather.unsaved(&scene, None, false).remove(0);
        let backup = write_data(&backups, None, &pending.finish(), round as u64).unwrap();
        save_to_file(&scene, &saved).unwrap();
        let (backup, save) = (
            std::fs::read(backup).unwrap(),
            std::fs::read(&saved).unwrap(),
        );
        assert!(
            backup == save,
            "round {round}: the backup is not the save's bytes"
        );
    }
}

#[test]
fn a_backup_after_a_few_edits_reads_only_those_entities() {
    let mut gather = Gather::default();
    let mut scene = Scene::new();
    let ids: Vec<u32> = (0..2000)
        .map(|i| scene.add_entity(format!("e{i}")))
        .collect();
    gather.unsaved(&scene, None, false);
    assert_eq!(
        gather.last_read(),
        Some(Refreshed::All),
        "the first reads the World"
    );
    scene.world.transform_mut(ids[5]).unwrap().position.x = 1.0;
    scene.world.set_name(ids[9], "renamed".into());
    gather.unsaved(&scene, None, false);
    assert_eq!(gather.last_read(), Some(Refreshed::Ids(2)));
    gather.unsaved(&scene, None, false);
    assert_eq!(gather.last_read(), Some(Refreshed::Ids(0)));
}

#[test]
fn of_several_loaded_scenes_only_the_edited_one_is_listed() {
    let dir = rusty_test_support::temp::dir();
    let (base, level) = files(&dir);
    let mut scene = open(&base, &level);
    let mut gather = Gather::default();
    assert!(gather.unsaved(&scene, Some(&base), false).is_empty());
    let door = scene.find_entity_by_name("Door").unwrap();
    scene.world.set_name(door, "Gate".into());
    let listed = gathered(&mut gather, &scene, Some(&base));
    assert_eq!(listed.len(), 1, "only the edited scene");
    assert_eq!(listed[0].0.as_deref(), Some(level.as_str()));
    assert!(named(&listed[0].1, "Gate") && !named(&listed[0].1, "Player"));
}

#[test]
fn a_loaded_scene_the_mark_reads_saved_is_not_compared_with_its_file() {
    let dir = rusty_test_support::temp::dir();
    let (base, level) = files(&dir);
    let scene = open(&base, &level);
    // Neither file is read again: one gone from disk still reads as saved.
    std::fs::remove_file(&level).unwrap();
    assert!(Gather::default()
        .unsaved(&scene, Some(&base), false)
        .is_empty());
}
