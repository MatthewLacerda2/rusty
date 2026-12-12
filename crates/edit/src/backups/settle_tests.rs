//! When an offer ends: the backup's own time against a save, and a save out of its name.

use std::path::Path;

use super::{folder_name, modified_ms, offers, settle_after_save, write};

#[test]
fn a_save_made_while_a_backup_was_still_being_written_is_newer_than_it() {
    let dir = rusty_test_support::temp::dir();
    let backups = dir.join("backups");
    let scene = dir.join("a.scene").to_string_lossy().into_owned();
    std::fs::write(&scene, "{}").unwrap();
    let saved = modified_ms(Path::new(&scene)).unwrap();
    // Gathered before the save, its file finished after it (a write is never older).
    let backup = write(&backups, Some(&scene), "{}", saved - 500).unwrap();
    assert!(modified_ms(&backup).unwrap() >= saved);
    assert!(offers(&backups).is_empty(), "the save holds the edit");
}

#[test]
fn saving_an_untitled_or_renamed_scene_ends_the_offer_of_its_backups() {
    let dir = rusty_test_support::temp::dir();
    let backups = dir.join("backups");
    let old = dir.join("old.scene").to_string_lossy().into_owned();
    let new = dir.join("new.scene").to_string_lossy().into_owned();
    write(&backups, None, "{}", 5).unwrap();
    write(&backups, Some(&old), "{}", 5).unwrap();
    assert_eq!(offers(&backups).len(), 2, "no file to be newer than either");
    std::fs::write(&new, "{}").unwrap();
    settle_after_save(&backups, None, &new);
    settle_after_save(&backups, Some(&old), &new);
    assert!(offers(&backups).is_empty(), "both edits are in new.scene");
    let saved = modified_ms(Path::new(&new)).unwrap();
    let later = write(&backups, None, "{}", saved + 1).unwrap();
    assert_eq!(
        offers(&backups)[0].backup,
        later,
        "a later edit is at risk again"
    );
}

#[test]
fn a_save_with_no_backups_writes_nothing() {
    let dir = rusty_test_support::temp::dir();
    let backups = dir.join("backups");
    let scene = dir.join("a.scene").to_string_lossy().into_owned();
    std::fs::write(&scene, "{}").unwrap();
    settle_after_save(&backups, None, &scene);
    settle_after_save(&backups, Some(&scene), &scene);
    assert!(!backups.join(folder_name(None)).exists());
    assert!(
        !backups.exists(),
        "a shipped game's Scene.Save leaves no folder"
    );
}
