use std::path::Path;
use std::time::Duration;

use super::write_unsaved;
use super::{dismiss, folder_name, modified_ms, offers, prune, restore, scene_of, write};
use super::{untitled_folder, DIR, KEEP, MAX_AGE_MS};
use crate::{load_from_file, save_to_file};
use rusty_scene::Scene;

const DAY_MS: u64 = 24 * 60 * 60 * 1000;

fn age(path: &Path, secs: i64) {
    let file = std::fs::File::options().write(true).open(path).unwrap();
    let now = file.metadata().unwrap().modified().unwrap();
    let moved = match secs >= 0 {
        true => now + Duration::from_secs(secs.unsigned_abs()),
        false => now - Duration::from_secs(secs.unsigned_abs()),
    };
    file.set_modified(moved).unwrap();
}

#[test]
fn a_folder_name_reads_back_as_its_scene() {
    for scene in ["assets/scenes/a.scene", "/tmp/x%y/b.scene", "c.scene"] {
        let named = folder_name(scene);
        assert!(!named.contains('/'), "{named}");
        assert_eq!(scene_of(&named), Some(Some(scene.to_string())));
    }
    assert_eq!(folder_name("./a.scene"), "a.scene");
    assert_eq!(scene_of(&untitled_folder(7)), Some(None));
    assert_eq!(scene_of("untitled-"), None, "a run's stamp is its digits");
    assert_eq!(scene_of("bad%zz"), None, "no folder of ours");
    assert_eq!(scene_of("cut%2"), None);
}

#[test]
fn each_backup_is_a_new_file_and_two_in_one_millisecond_both_stay() {
    let dir = rusty_test_support::temp::dir();
    let first = write(&dir, Some("a.scene"), "one", 5).unwrap();
    let second = write(&dir, Some("a.scene"), "two", 5).unwrap();
    assert_ne!(first, second);
    assert_eq!(std::fs::read_to_string(&first).unwrap(), "one");
    assert_eq!(std::fs::read_to_string(&second).unwrap(), "two");
    assert_eq!(first.parent(), second.parent(), "one folder per scene");
}

#[test]
fn pruning_deletes_backups_past_two_days_but_never_a_scenes_ten_newest() {
    let dir = rusty_test_support::temp::dir();
    let now = 30 * DAY_MS;
    let old: Vec<_> = (0..12)
        .map(|i| write(&dir, Some("a.scene"), "a", i).unwrap())
        .collect();
    let recent: Vec<_> = (0..2)
        .map(|i| write(&dir, Some("a.scene"), "a", now - i).unwrap())
        .collect();
    let lone: Vec<_> = (0..3)
        .map(|i| write(&dir, Some("b.scene"), "b", i).unwrap())
        .collect();
    let fresh_but_past_ten = write(&dir, Some("c.scene"), "c", now - MAX_AGE_MS + 1).unwrap();
    for i in 0..KEEP as u64 {
        write(&dir, Some("c.scene"), "c", now - i).unwrap();
    }
    let deleted = prune(&dir, now);
    assert_eq!(deleted.len(), 4, "a's oldest four: {deleted:?}");
    assert!(old[..4].iter().all(|p| !p.exists()));
    assert!(
        old[4..].iter().chain(&recent).all(|p| p.exists()),
        "a's ten newest stay"
    );
    assert!(
        lone.iter().all(|p| p.exists()),
        "ten newest, whatever their age"
    );
    assert!(fresh_but_past_ten.exists(), "past ten but not two days old");
    assert!(prune(&dir, now).is_empty());
}

#[test]
fn a_backup_is_offered_until_its_scene_is_saved_after_it_or_it_is_turned_down() {
    let dir = rusty_test_support::temp::dir();
    let backups = dir.join(DIR);
    let scene = dir.join("a.scene").to_string_lossy().into_owned();
    std::fs::write(&scene, "{}").unwrap();
    let saved = modified_ms(Path::new(&scene)).unwrap();
    let backup = write(&backups, Some(&scene), "{}", saved + 60_000).unwrap();
    let found = offers(&backups);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].scene.as_deref(), Some(scene.as_str()));
    assert_eq!(found[0].backup, backup);
    for verb in ["Editor.RestoreBackup", "Editor.DismissBackup"] {
        assert!(found[0].warning().contains(verb), "{}", found[0].warning());
    }
    age(Path::new(&scene), 120);
    assert!(offers(&backups).is_empty(), "a save after the backup");
    let untitled = write(&backups, None, "{}", 2).unwrap();
    let found = offers(&backups);
    assert_eq!(found.len(), 1, "a scene never saved has nothing newer");
    dismiss(&found[0].backup).unwrap();
    assert!(offers(&backups).is_empty());
    let newer = write(&backups, None, "{}", 3).unwrap();
    assert_eq!(
        offers(&backups)[0].backup,
        newer,
        "a newer one is offered again"
    );
    assert!(untitled.exists(), "turning one down deletes nothing");
    assert!(
        dismiss(&dir.join("loose.scene")).is_err(),
        "outside a folder"
    );
}

#[test]
fn a_crash_after_a_backup_leaves_the_edit_for_the_next_open_to_restore() {
    let dir = rusty_test_support::temp::dir();
    let backups = dir.join(DIR);
    let path = dir.join("level.scene").to_string_lossy().into_owned();
    let mut scene = Scene::new();
    scene.add_entity("Saved".into());
    save_to_file(&scene, &path).unwrap();
    let after_the_save = modified_ms(Path::new(&path)).unwrap() + 1;
    let (backups_at, path_at) = (backups.clone(), path.clone());
    let crashed = std::thread::spawn(move || {
        let mut scene = Scene::new();
        load_from_file(&mut scene, &path_at).unwrap();
        scene.add_entity("Unsaved".into());
        write_unsaved(&backups_at, &scene, Some(&path_at), after_the_save).unwrap();
        panic!("the editor crashed with an unsaved edit");
    })
    .join();
    assert!(crashed.is_err());
    let found = offers(&backups);
    assert_eq!(found.len(), 1, "the next open finds it");
    assert_eq!(restore(&found[0].backup).unwrap(), path);
    let mut reopened = Scene::new();
    load_from_file(&mut reopened, &path).unwrap();
    assert!(reopened.find_entity_by_name("Unsaved").is_some());
    assert!(
        offers(&backups).is_empty(),
        "restored: the scene's file is newer"
    );
}

#[test]
fn restoring_refuses_an_untitled_or_broken_backup_and_leaves_the_scene_alone() {
    let dir = rusty_test_support::temp::dir();
    let backups = dir.join(DIR);
    let untitled = write(&backups, None, "{}", 1).unwrap();
    assert!(restore(&untitled).unwrap_err().contains("never saved"));
    let scene = dir.join("a.scene").to_string_lossy().into_owned();
    std::fs::write(&scene, "kept").unwrap();
    let broken = write(&backups, Some(&scene), "{ not json", 1).unwrap();
    assert!(restore(&broken).is_err());
    assert_eq!(std::fs::read_to_string(&scene).unwrap(), "kept");
    let stray = dir.join("loose.scene");
    std::fs::write(&stray, "{}").unwrap();
    assert!(restore(&stray).is_err(), "outside a backup folder");
}
