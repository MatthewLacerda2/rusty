//! A Generate Lighting dropped during its probe step says what reached the scene: the
//! lightmaps did, the probes did not. The probe step bakes from a snapshot, so
//! a probe removed midway, or the scene saved elsewhere, drops it with the probes'
//! old lighting kept.

use glam::Vec3;

use super::{poll, ActiveBake, Step};
use crate::EditorUi;
use rusty_dev::bake::generate_lighting::start_probes;
use rusty_navigation::NavigationGraph;
use rusty_scene::Scene;
use rusty_script::scripting::{ConsoleLogs, LogLevel};

/// An editor whose bake is in its probe step on a saved scene with two reflection
/// probes.
fn probing(name: &str) -> (EditorUi, Scene, String) {
    let dir = rusty_test_support::temp::dir().join(format!("bake_drop_{name}"));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("level.scene").to_string_lossy().into_owned();
    let mut scene = Scene::new();
    for x in [0.0, 4.0] {
        let set = &mut scene.reflection_probes;
        let i = set.add(Vec3::new(x, 1.0, 0.0), Vec3::splat(2.0));
        set.edit(i, |p| p.manual = true);
    }
    scene.lighting_settings.reflections.resolution = 16;
    let mut editor = EditorUi::new(Default::default());
    editor.set_current_scene_path(Some(path.clone()));
    let job = start_probes(&mut scene, &path, None).unwrap();
    editor.dev.lightmap_bake = Some(ActiveBake {
        step: Step::Probes {
            job: Box::new(job),
            lightmaps: super::Baked {
                maps: 0,
                ran: rusty_dev::bake::lightmap::Ran::cpu("test"),
            },
            path: path.clone(),
        },
        scene: scene.id(),
        path: Some(path.clone()),
    });
    (editor, scene, path)
}

fn poll_once(editor: &mut EditorUi, scene: &mut Scene, console: &mut ConsoleLogs) {
    let nav = NavigationGraph::new(-8.0, 8.0, -8.0, 8.0, 1.0);
    poll(editor, &egui::Context::default(), scene, console, &nav);
}

fn last_warning(console: &ConsoleLogs) -> &str {
    let (line, level) = console.messages.last().unwrap();
    assert_eq!(*level, LogLevel::Warning, "{line}");
    line
}

#[test]
fn gpu_a_probe_removed_midway_drops_the_bake_and_says_what_was_applied() {
    let (mut editor, mut scene, _) = probing("removed");
    let mut console = ConsoleLogs::new();
    poll_once(&mut editor, &mut scene, &mut console);
    assert!(scene.lighting_bake_running, "a script's bake waits");
    scene.reflection_probes.remove(0);
    editor.follow_edits(&mut scene);
    editor.is_dirty = false;
    poll_once(&mut editor, &mut scene, &mut console);
    assert!(editor.dev.lightmap_bake.is_none());
    assert!(!scene.lighting_bake_running);
    let line = last_warning(&console);
    assert!(line.contains("the probes changed"), "{line}");
    assert!(line.contains("lightmaps were applied"), "{line}");
    editor.follow_edits(&mut scene);
    assert!(editor.is_dirty, "the applied lightmaps still need saving");
    assert!(scene.reflection_probes.probes[0].cubemap_path.is_empty());
}

#[test]
fn gpu_a_replaced_scene_drops_the_bake_without_claiming_lightmaps() {
    let (mut editor, _, _) = probing("replaced");
    let mut console = ConsoleLogs::new();
    poll_once(&mut editor, &mut Scene::new(), &mut console);
    assert!(editor.dev.lightmap_bake.is_none());
    let line = last_warning(&console);
    assert_eq!(line, "Generate Lighting dropped: the open scene changed");
}

/// Save As mid-step: the bake would write the old file as if it were current.
#[test]
fn gpu_saving_elsewhere_midway_drops_the_bake() {
    let (mut editor, mut scene, path) = probing("save_as");
    let mut console = ConsoleLogs::new();
    // The first poll finishes the (empty) light-probe pass, the second stages a cube.
    poll_once(&mut editor, &mut scene, &mut console);
    poll_once(&mut editor, &mut scene, &mut console);
    let dir = rusty_dev::bake::reflection::reflection_dir(&path);
    assert!(staged(&dir), "a cube is staged before the save");
    let elsewhere = path.replace("level.scene", "copy.scene");
    editor.set_current_scene_path(Some(elsewhere));
    poll_once(&mut editor, &mut scene, &mut console);
    assert!(editor.dev.lightmap_bake.is_none());
    let line = last_warning(&console);
    assert!(line.contains("saved elsewhere"), "{line}");
    assert!(line.contains("probes kept their old lighting"), "{line}");
    assert!(!staged(&dir), "the dropped bake's staged cubes are gone");
}

/// Whether `dir` holds a staged (`.baking`) cube.
fn staged(dir: &std::path::Path) -> bool {
    let entries = std::fs::read_dir(dir).unwrap().flatten();
    entries
        .into_iter()
        .any(|e| e.file_name().to_string_lossy().ends_with(".baking"))
}
