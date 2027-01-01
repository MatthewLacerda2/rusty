//! The Bake Occlusion button: the PVS bakes on a worker, then lands on
//! the scene and beside its file, with no lightmap or probe step.

use super::{poll, start_occlusion, Step};
use crate::EditorUi;
use rusty_lighting::occlusion::test_level::corridors;
use rusty_navigation::NavigationGraph;
use rusty_scene::lighting::occlusion::occlusion_path;
use rusty_scene::Scene;
use rusty_script::scripting::{ConsoleLogs, LogLevel};

/// The corridors level saved under `tag`, open in an editor whose Bake Occlusion
/// was just pressed.
fn started(tag: &str) -> (EditorUi, Scene, String, ConsoleLogs) {
    let dir = rusty_test_support::temp::dir().join(format!("editor_bake_occlusion_{tag}"));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("level.scene").to_string_lossy().into_owned();
    let mut scene = corridors();
    rusty_edit::save_to_file(&scene, &path).unwrap();
    let mut editor = EditorUi::new(Default::default());
    editor.set_current_scene_path(Some(path.clone()));
    let mut console = ConsoleLogs::default();
    let nav = NavigationGraph::new(-8.0, 8.0, -8.0, 8.0, 1.0);
    start_occlusion(&mut editor, &mut scene, &mut console, &nav);
    let active = editor.dev.lightmap_bake.as_ref().expect("started");
    assert!(matches!(active.step, Step::OcclusionOnly { .. }));
    assert!(scene.lighting_queue.running, "a script's bake waits");
    (editor, scene, path, console)
}

/// Poll until the bake ends.
fn run(editor: &mut EditorUi, scene: &mut Scene, console: &mut ConsoleLogs) {
    let nav = NavigationGraph::new(-8.0, 8.0, -8.0, 8.0, 1.0);
    let ctx = egui::Context::default();
    let start = std::time::Instant::now();
    while start.elapsed() < std::time::Duration::from_secs(60) {
        poll(editor, &ctx, scene, console, &nav);
        if editor.dev.lightmap_bake.is_none() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("the bake never ended");
}

#[test]
fn the_button_bakes_the_pvs_alone_and_writes_it() {
    let (mut editor, mut scene, path, mut console) = started("writes");
    let scene_text = std::fs::read(&path).unwrap();
    run(&mut editor, &mut scene, &mut console);
    editor.follow_edits(&mut scene);
    assert!(!scene.lighting_queue.running && !editor.is_dirty);
    assert!(scene.occlusion.is_some() && occlusion_path(&path).is_file());
    assert_eq!(std::fs::read(&path).unwrap(), scene_text, "scene untouched");
    let said = (console.messages.iter()).any(|(m, _)| m.starts_with("Baked occlusion"));
    assert!(said, "{:?}", console.messages);
}

/// The PVS applied but its file not written: the scene's next save writes it, so
/// the editor marks it unsaved.
#[test]
fn a_pvs_it_could_not_write_marks_the_scene_unsaved() {
    let (mut editor, mut scene, path, mut console) = started("unwritable");
    // A folder in the file's place: the write fails.
    std::fs::create_dir_all(occlusion_path(&path)).unwrap();
    run(&mut editor, &mut scene, &mut console);
    assert!(scene.occlusion.is_some(), "applied");
    editor.follow_edits(&mut scene);
    assert!(editor.is_dirty, "the save that writes it is owed");
    let (line, level) = console.messages.last().unwrap();
    assert_eq!(*level, LogLevel::Error);
    assert!(line.starts_with("Bake Occlusion failed"), "{line}");
}

#[test]
fn a_replaced_scene_drops_it_under_its_own_name() {
    let (mut editor, _, _, mut console) = started("replaced");
    run(&mut editor, &mut Scene::new(), &mut console);
    let (line, level) = console.messages.last().unwrap();
    assert_eq!(*level, LogLevel::Warning);
    assert_eq!(line, "Bake Occlusion dropped: the open scene changed");
}
