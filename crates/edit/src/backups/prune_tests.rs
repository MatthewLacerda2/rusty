//! Pruning per folder: a run's untitled folder is a scene of its own, and the backup a
//! folder offers is never deleted.

use super::{announce, offers, prune, this_runs_untitled_folder, write, KEEP, MAX_AGE_MS};
use crate::load_from_file;

#[test]
fn each_runs_untitled_folder_keeps_its_own_ten_and_an_emptied_one_goes() {
    let dir = rusty_test_support::temp::dir();
    let backups = dir.join("backups");
    let emptied = backups.join("untitled-424241");
    std::fs::create_dir_all(&emptied).unwrap();
    std::fs::write(emptied.join("settled"), "1").unwrap();
    for at in 0..(KEEP as u64 + 2) {
        write(&backups, None, "{}", at).unwrap();
    }
    let deleted = prune(&backups, 10 * MAX_AGE_MS);
    assert_eq!(deleted.len(), 2, "this run's two past its ten newest");
    assert!(!emptied.exists(), "a folder with no backup goes");
    let this_run = backups.join(this_runs_untitled_folder().unwrap());
    assert_eq!(std::fs::read_dir(this_run).unwrap().count(), KEEP);
}

#[test]
fn an_old_untitled_crash_backup_offered_on_open_survives_the_prune_and_restores() {
    let dir = rusty_test_support::temp::dir();
    let backups = dir.join("backups");
    let now = 10 * MAX_AGE_MS;
    let crashed = backups.join("untitled-1").join("0000000000001.scene");
    std::fs::create_dir_all(crashed.parent().unwrap()).unwrap();
    let mut scene = rusty_scene::Scene::new();
    scene.add_entity("Unsaved".into());
    let source = dir.join("source.scene").to_string_lossy().into_owned();
    crate::save_to_file(&scene, &source).unwrap();
    std::fs::copy(&source, &crashed).unwrap();
    // Ten newer untitled backups, from later runs that each settled theirs.
    for run in 0..KEEP as u64 {
        let folder = backups.join(format!("untitled-{}", 100 + run));
        std::fs::create_dir_all(&folder).unwrap();
        let at = now - run;
        std::fs::write(folder.join(format!("{at:013}.scene")), "{}").unwrap();
        std::fs::write(folder.join("settled"), at.to_string()).unwrap();
    }
    let offered = announce(&backups);
    assert_eq!(offered.len(), 1, "{offered:?}");
    assert_eq!(offered[0].backup, crashed);
    prune(&backups, now);
    assert_eq!(offers(&backups), offered, "still offered");
    let mut restored = rusty_scene::Scene::new();
    load_from_file(&mut restored, &crashed.to_string_lossy()).unwrap();
    assert!(restored.find_entity_by_name("Unsaved").is_some());
}

#[test]
fn an_old_settled_untitled_folder_goes_whole_and_an_offered_or_recent_one_stays() {
    let dir = rusty_test_support::temp::dir();
    let backups = dir.join("backups");
    let now = 10 * MAX_AGE_MS;
    let folder = |name: &str, newest: u64, settled: Option<u64>| {
        let folder = backups.join(name);
        std::fs::create_dir_all(&folder).unwrap();
        for at in (newest - 2)..=newest {
            std::fs::write(folder.join(format!("{at:013}.scene")), "{}").unwrap();
        }
        if let Some(at) = settled {
            std::fs::write(folder.join("settled"), at.to_string()).unwrap();
        }
        folder
    };
    let spent = folder("untitled-1", 100, Some(100));
    let offered = folder("untitled-2", 100, Some(99));
    let recent = folder("untitled-3", now - 1, Some(now));
    let named = folder("a.scene", 100, Some(100));
    let deleted = prune(&backups, now);
    assert_eq!(deleted.len(), 3, "{deleted:?}");
    assert!(!spent.exists(), "settled and old: gone, its note included");
    assert_eq!(
        offers(&backups).len(),
        1,
        "the unsettled one is still offered"
    );
    assert_eq!(std::fs::read_dir(&offered).unwrap().count(), 4);
    assert!(
        recent.exists() && named.exists(),
        "recent, or a saved scene's: kept"
    );
}
