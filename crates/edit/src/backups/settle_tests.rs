//! When an offer ends: the backup's own time against a save, and a save out of its name.

use std::path::Path;

use super::{dismiss, modified_ms, offers, prune, restore, this_runs_untitled_folder};
use super::{settle_after_save, write, DIR, KEEP};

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
fn saving_this_runs_untitled_scene_leaves_an_earlier_runs_crash_offered() {
    let dir = rusty_test_support::temp::dir();
    let backups = dir.join("backups");
    let crashed = backups.join("untitled-424242").join("0000000000001.scene");
    std::fs::create_dir_all(crashed.parent().unwrap()).unwrap();
    std::fs::write(&crashed, "{}").unwrap();
    write(&backups, None, "{}", 2).unwrap();
    let saved = dir.join("b.scene").to_string_lossy().into_owned();
    std::fs::write(&saved, "{}").unwrap();
    settle_after_save(&backups, None, &saved);
    let found = offers(&backups);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(
        found[0].backup, crashed,
        "the crash's edit is not in b.scene"
    );
}

#[test]
fn saving_a_loaded_backup_elsewhere_ends_its_offer() {
    let dir = rusty_test_support::temp::dir();
    let backups = dir.join(DIR);
    let backup = backups.join("untitled-424242").join("0000000000001.scene");
    std::fs::create_dir_all(backup.parent().unwrap()).unwrap();
    std::fs::write(&backup, "{}").unwrap();
    let saved = dir.join("level.scene").to_string_lossy().into_owned();
    std::fs::write(&saved, "{}").unwrap();
    // A script's Scene.Load(backup) makes the backup the active path; Scene.Save(path) follows.
    settle_after_save(
        Path::new("elsewhere"),
        Some(&backup.to_string_lossy()),
        &saved,
    );
    assert!(offers(&backups).is_empty());
}

#[test]
fn a_file_outside_the_backup_folder_is_refused_and_left_alone() {
    let dir = rusty_test_support::temp::dir();
    let level = dir.join("assets/levels/1.scene");
    std::fs::create_dir_all(level.parent().unwrap()).unwrap();
    std::fs::write(&level, "{}").unwrap();
    assert!(dismiss(&level).is_err());
    assert!(restore(&level).is_err());
    assert!(!dir.join("assets/levels/settled").exists());
    assert!(!dir.join("assets/levels.scene").exists() && !dir.join("levels").exists());
}

#[test]
fn every_runs_untitled_backups_are_pruned_as_one_scene_and_an_emptied_folder_goes() {
    let dir = rusty_test_support::temp::dir();
    let backups = dir.join("backups");
    let earlier = backups.join("untitled-424242");
    std::fs::create_dir_all(&earlier).unwrap();
    std::fs::write(earlier.join("0000000000001.scene"), "{}").unwrap();
    std::fs::write(earlier.join("settled"), "1").unwrap();
    for at in 2..(KEEP as u64 + 2) {
        write(&backups, None, "{}", at).unwrap();
    }
    let deleted = prune(&backups, 10 * super::MAX_AGE_MS);
    assert_eq!(deleted.len(), 1, "only the eleventh newest untitled one");
    assert!(!earlier.exists(), "its run's folder is empty");
    let this_run = backups.join(this_runs_untitled_folder().unwrap());
    assert_eq!(std::fs::read_dir(this_run).unwrap().count(), KEEP);
}

#[test]
fn a_save_with_no_backups_writes_nothing() {
    let dir = rusty_test_support::temp::dir();
    let backups = dir.join("backups");
    let scene = dir.join("a.scene").to_string_lossy().into_owned();
    std::fs::write(&scene, "{}").unwrap();
    settle_after_save(&backups, None, &scene);
    settle_after_save(&backups, Some(&scene), &scene);
    assert!(
        !backups.exists(),
        "a shipped game's Scene.Save leaves no folder"
    );
}
