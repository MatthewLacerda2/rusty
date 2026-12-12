//! Of several loaded scenes, an event that marks every scene edited (an Undo or Redo, a Stop,
//! Set Active Scene) backs up and offers only the scene whose document differs from its file;
//! a followed reload marks none.

use super::{offers, write_unsaved};
use crate::scenes::save_all;
use crate::scenes::tests::{files, open};
use crate::snapshot::SceneSnapshot;
use rusty_scene::Scene;

/// Later than any save the test makes, so every backup is newer than its scene.
const LATER_MS: u64 = u64::MAX / 2;

/// `base` and `level` loaded and saved, `level`'s door renamed; `event` runs after.
fn backed_up(event: fn(&mut Scene, &str)) -> (Vec<Option<String>>, String, String) {
    let dir = rusty_test_support::temp::dir();
    let (base, level) = files(&dir);
    let mut scene = open(&base, &level);
    save_all(&scene, Some(&base)).unwrap();
    scene.begin_edits();
    let door = scene.find_entity_by_name("Door").unwrap();
    scene.world.set_name(door, "Gate".into());
    scene.commit_edits(None);
    event(&mut scene, &level);
    assert!(
        scene.edited_since_recorded(&base),
        "the event marks the untouched scene too, or this test proves nothing"
    );
    let backups = dir.join("backups");
    let written = write_unsaved(&backups, &scene, Some(&base), LATER_MS).unwrap();
    assert_eq!(written.len(), 1, "one backup: {written:?}");
    let offered = offers(&backups).into_iter().map(|o| o.scene).collect();
    (offered, base, level)
}

fn only_level(event: fn(&mut Scene, &str)) {
    let (offered, base, level) = backed_up(event);
    assert!(!offered.contains(&Some(base)), "base matches its file");
    assert_eq!(offered, [Some(level)]);
}

#[test]
fn an_undo_then_redo_backs_up_and_offers_only_the_edited_scene() {
    only_level(|scene, _| {
        assert!(scene.undo().is_some() && scene.redo().is_some());
    });
}

#[test]
fn a_stop_backs_up_and_offers_only_the_edited_scene() {
    only_level(|scene, _| SceneSnapshot::capture(scene).restore(scene));
}

#[test]
fn set_active_scene_backs_up_and_offers_only_the_edited_scene() {
    only_level(|scene, level| {
        let (handle, _) = crate::scenes::loaded_at(scene, level).unwrap();
        assert!(scene.set_active_scene(handle).is_some());
    });
}

#[test]
fn a_reload_with_a_later_scene_active_leaves_every_mark_clean() {
    let dir = rusty_test_support::temp::dir();
    let (base, level) = files(&dir);
    let mut scene = open(&base, &level);
    let (handle, _) = crate::scenes::loaded_at(&scene, &level).unwrap();
    scene.set_active_scene(handle);
    save_all(&scene, Some(&base)).unwrap();
    let text = std::fs::read_to_string(&base).unwrap();
    let data = rusty_scene::parse_scene_text(&text, &base).unwrap();
    crate::scenes::reload_loaded(&mut scene, &base, text, data).unwrap();
    assert_eq!(scene.loaded.path_of(scene.loaded.active()), Some(&*level));
    for path in [&base, &level] {
        assert!(!scene.edited_since_recorded(path), "{path} reads edited");
    }
}
