use std::time::Instant;

use super::{Schedule, INTERVAL};
use crate::EditorUi;
use rusty_core::application::Application;
use rusty_edit::backups::{self, KEEP};
use rusty_scene::Scene;
use rusty_script::scripting::ConsoleLogs;

#[test]
fn a_backup_falls_due_an_interval_after_the_scene_reads_unsaved_and_a_save_stops_it() {
    let mut schedule = Schedule::default();
    let start = Instant::now();
    assert!(!schedule.due(start, false) && schedule.next().is_none());
    assert!(
        !schedule.due(start, true),
        "the first unsaved frame starts the wait"
    );
    assert_eq!(schedule.next(), Some(start + INTERVAL));
    assert!(!schedule.due(start + INTERVAL / 2, true));
    assert!(schedule.due(start + INTERVAL, true));
    assert!(!schedule.due(start + INTERVAL, true), "once per interval");
    assert!(schedule.due(start + INTERVAL * 2, true));
    assert!(!schedule.due(start + INTERVAL * 3, false), "saved");
    assert!(schedule.next().is_none());
}

fn editor_on(path: Option<&str>) -> EditorUi {
    let mut editor = EditorUi::new(Default::default());
    editor.set_current_scene_path(path.map(str::to_string));
    editor
}

#[test]
fn switching_pruning_off_keeps_every_backup() {
    let dir = rusty_test_support::temp::dir();
    let mut app = Application::new();
    app.open(dir.join("project.rusty")).unwrap();
    let backups_dir = dir.join("backups");
    for at in 0..(KEEP as u64 + 3) {
        backups::write(&backups_dir, None, "{}", at).unwrap();
    }
    let mut scene = Scene::new();
    scene.add_entity("Crate".into());
    app.set_backup_pruning(false).unwrap();
    let mut schedule = Schedule::default();
    schedule.back_up(&backups_dir, &editor_on(None), &scene, &mut app);
    schedule.wait();
    let count = || {
        let untitled = backups::this_runs_untitled_folder().unwrap();
        std::fs::read_dir(backups_dir.join(untitled))
            .unwrap()
            .count()
    };
    assert_eq!(count(), KEEP + 4, "the old ones stay, the new one is added");
    app.set_backup_pruning(true).unwrap();
    schedule.back_up(&backups_dir, &editor_on(None), &scene, &mut app);
    schedule.wait();
    assert_eq!(
        count(),
        KEEP,
        "on: those past two days and the ten newest go"
    );
}

#[test]
fn restoring_from_the_dialog_opens_the_scene_with_the_backups_edit() {
    let dir = rusty_test_support::temp::dir();
    let path = dir.join("a.scene").to_string_lossy().into_owned();
    let mut scene = Scene::new();
    rusty_edit::save_to_file(&scene, &path).unwrap();
    scene.add_entity("Unsaved".into());
    let written = backups::write_unsaved(&dir.join(backups::DIR), &scene, Some(&path), 1).unwrap();
    let offer = backups::Offer {
        scene: Some(path.clone()),
        backup: written[0].clone(),
    };
    let (mut editor, mut console) = (editor_on(Some(&path)), ConsoleLogs::new());
    let mut fresh = Scene::new();
    editor
        .restore_backup(&mut fresh, &mut console, &offer)
        .unwrap();
    assert!(fresh.find_entity_by_name("Unsaved").is_some());
    assert_eq!(editor.current_scene_path().as_deref(), Some(path.as_str()));
    assert!(!editor.is_dirty, "the scene's file holds it now");
}

#[test]
fn an_untitled_backup_that_does_not_load_leaves_the_open_scene_and_the_offer_alone() {
    let dir = rusty_test_support::temp::dir();
    let path = dir.join("open.scene").to_string_lossy().into_owned();
    let mut scene = Scene::new();
    scene.add_entity("Open".into());
    rusty_edit::save_to_file(&scene, &path).unwrap();
    let backup = backups::write(&dir.join(backups::DIR), None, "{ an older format", 1).unwrap();
    let offer = backups::Offer {
        scene: None,
        backup,
    };
    let (mut editor, mut console) = (editor_on(Some(&path)), ConsoleLogs::new());
    assert!(editor
        .restore_backup(&mut scene, &mut console, &offer)
        .is_err());
    assert!(scene.find_entity_by_name("Open").is_some());
    assert_eq!(editor.current_scene_path().as_deref(), Some(path.as_str()));
    assert!(
        !editor.is_dirty,
        "Ctrl+S still saves to the open scene's file"
    );
    assert_eq!(
        backups::offers(&dir.join(backups::DIR)),
        vec![offer],
        "offered again"
    );
}

#[test]
fn a_restored_untitled_backup_stops_being_offered_once_saved_as_a_file() {
    let dir = rusty_test_support::temp::dir();
    let backups_dir = dir.join(backups::DIR);
    let mut scene = Scene::new();
    scene.add_entity("Unsaved".into());
    let source = dir.join("source.scene").to_string_lossy().into_owned();
    rusty_edit::save_to_file(&scene, &source).unwrap();
    let text = std::fs::read_to_string(&source).unwrap();
    let backup = backups::write(&backups_dir, None, &text, 1).unwrap();
    let offer = backups::offers(&backups_dir).remove(0);
    assert_eq!(offer.backup, backup);
    let (mut editor, mut console) = (editor_on(None), ConsoleLogs::new());
    let mut fresh = Scene::new();
    editor
        .restore_backup(&mut fresh, &mut console, &offer)
        .unwrap();
    assert!(editor.current_scene_path().is_none() && editor.is_dirty);
    let saved = dir.join("level.scene").to_string_lossy().into_owned();
    editor.save_scene_to(&fresh, &mut console, &saved).unwrap();
    assert!(
        backups::offers(&backups_dir).is_empty(),
        "the edit is in level.scene"
    );
}
