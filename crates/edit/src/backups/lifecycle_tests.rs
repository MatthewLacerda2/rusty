//! The backup lifecycle's cells the other tests leave: a scene that matches its file again
//! (edited back to it) settles its older backup; a mark that reads clean writes and settles
//! nothing, and a match settles only what this run wrote, so a crash backup taken before this
//! run stays offered.

use super::{file_at, folder_name, offers, write, write_unsaved};
use crate::save_to_file;
use crate::scenes::save_all;
use crate::scenes::tests::{files, open};
use rusty_scene::Scene;

/// Later than any save the test makes, so every backup is newer than its scene.
const LATER_MS: u64 = u64::MAX / 2;

fn rename(scene: &mut Scene, from: &str, to: &str) {
    scene.begin_edits();
    let door = scene.find_entity_by_name(from).unwrap();
    scene.world.set_name(door, to.into());
    scene.commit_edits();
}

fn rename_door(scene: &mut Scene) {
    rename(scene, "Door", "Gate");
}

#[test]
fn a_loaded_scene_edited_back_to_its_file_no_longer_offers_its_older_backup() {
    let dir = rusty_test_support::temp::dir();
    let backups = dir.join("backups");
    let (base, level) = files(&dir);
    let mut scene = open(&base, &level);
    save_all(&scene, Some(&base)).unwrap();
    rename_door(&mut scene);
    let t1 = write_unsaved(&backups, &scene, Some(&base), LATER_MS).unwrap();
    assert_eq!(offers(&backups).len(), 1, "T1 holds the rename: {t1:?}");
    rename(&mut scene, "Gate", "Door");
    assert!(scene.edited_since_recorded(&level), "the mark stays edited");
    let t2 = write_unsaved(&backups, &scene, Some(&base), LATER_MS + 1).unwrap();
    assert!(t2.is_empty(), "both scenes match their files: {t2:?}");
    assert!(
        offers(&backups).is_empty(),
        "T1 would restore the reverted rename"
    );
    assert!(
        !backups.join(folder_name(&base)).exists(),
        "base had no folder"
    );
}

#[test]
fn a_lone_scene_edited_back_to_its_file_no_longer_offers_its_older_backup() {
    let dir = rusty_test_support::temp::dir();
    let backups = dir.join("backups");
    let path = dir.join("a.scene").to_string_lossy().into_owned();
    let mut scene = Scene::new();
    let crate_ = scene.add_entity("Crate".into());
    save_to_file(&scene, &path).unwrap();
    rename(&mut scene, "Crate", "Barrel");
    assert_eq!(
        write_unsaved(&backups, &scene, Some(&path), LATER_MS)
            .unwrap()
            .len(),
        1
    );
    rename(&mut scene, "Barrel", "Crate");
    let later = write_unsaved(&backups, &scene, Some(&path), LATER_MS + 1).unwrap();
    assert!(later.is_empty(), "the scene matches its file: {later:?}");
    assert!(offers(&backups).is_empty());
    scene.world.set_name(crate_, "Keg".into());
    let edited = write_unsaved(&backups, &scene, Some(&path), LATER_MS + 2).unwrap();
    assert_eq!(
        offers(&backups)[0].backup,
        edited[0],
        "a later edit is offered again"
    );
}

#[test]
fn a_bake_that_marks_every_scene_writes_none_that_matches_its_file() {
    let dir = rusty_test_support::temp::dir();
    let backups = dir.join("backups");
    let (base, level) = files(&dir);
    let mut scene = open(&base, &level);
    save_all(&scene, Some(&base)).unwrap();
    // A bake's write that leaves the documents as saved: its lighting block went to the file.
    let _ = &mut *scene.lightmaps;
    assert!(scene.edited_since_recorded(&base) && scene.edited_since_recorded(&level));
    let written = write_unsaved(&backups, &scene, Some(&base), LATER_MS).unwrap();
    assert!(written.is_empty(), "{written:?}");
    assert!(offers(&backups).is_empty());
}

#[test]
fn a_scene_the_mark_reads_saved_leaves_an_earlier_runs_crash_backup_offered() {
    let dir = rusty_test_support::temp::dir();
    let backups = dir.join("backups");
    let (base, level) = files(&dir);
    let lone = dir.join("lone.scene").to_string_lossy().into_owned();
    let mut alone = Scene::new();
    alone.add_entity("Crate".into());
    save_to_file(&alone, &lone).unwrap();
    let mut crashed =
        [&level, &lone].map(|scene| write(&backups, Some(scene), "{}", LATER_MS).unwrap());
    let set = open(&base, &level);
    for (scene, current) in [(&set, &base), (&alone, &lone)] {
        let written = write_unsaved(&backups, scene, Some(current), LATER_MS + 1).unwrap();
        assert!(written.is_empty(), "{written:?}");
    }
    let mut found: Vec<_> = offers(&backups).into_iter().map(|o| o.backup).collect();
    found.sort();
    crashed.sort();
    assert_eq!(found, crashed, "a clean mark settles nothing");
}

#[test]
fn a_scene_edited_back_to_its_file_leaves_an_earlier_runs_crash_backup_offered() {
    let dir = rusty_test_support::temp::dir();
    let backups = dir.join("backups");
    let (base, level) = files(&dir);
    let mut scene = open(&base, &level);
    save_all(&scene, Some(&base)).unwrap();
    // Left by a run that crashed: written straight to disk, not by this process.
    let crashed = file_at(&backups.join(folder_name(&level)), LATER_MS);
    std::fs::create_dir_all(crashed.parent().unwrap()).unwrap();
    std::fs::write(&crashed, "{}").unwrap();
    rename_door(&mut scene);
    rename(&mut scene, "Gate", "Door");
    assert!(scene.edited_since_recorded(&level), "the mark reads edited");
    let written = write_unsaved(&backups, &scene, Some(&base), LATER_MS + 1).unwrap();
    assert!(written.is_empty(), "the set matches its files: {written:?}");
    let found: Vec<_> = offers(&backups).into_iter().map(|o| o.backup).collect();
    assert_eq!(found, [crashed], "this run wrote none of level's backups");
}
