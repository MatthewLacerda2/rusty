use glam::Vec3;

use super::{poll, ActiveBake, Step};
use crate::EditorUi;
use rusty_dev::bake::occlusion::{reach, OcclusionBakeJob};
use rusty_dev::bake::sound::{bake_sound_paths, last_asked};
use rusty_edit::LightingSave;
use rusty_lighting::occlusion::test_level::block;
use rusty_navigation::NavigationGraph;
use rusty_scene::lighting::bake_status::BakeStatus;
use rusty_scene::sound_paths::path_of;
use rusty_scene::Scene;
use rusty_script::scripting::ConsoleLogs;

fn wall(scene: &mut Scene, x: f32) {
    let (lo, hi) = (Vec3::new(x, 0.0, -0.5), Vec3::new(x + 1.0, 3.0, 0.5));
    block(scene, "Wall", lo, hi);
}

/// A saved scene in Generate Lighting's occlusion step, run to its end; the console's lines.
fn generated(name: &str, had_paths: bool) -> (Scene, String, Vec<String>) {
    let path = rusty_test_support::temp::lua_path(name);
    let mut scene = Scene::new();
    wall(&mut scene, 0.0);
    let nav = NavigationGraph::new(-8.0, 8.0, -8.0, 8.0, 1.0);
    if had_paths {
        let asked = last_asked(&scene);
        bake_sound_paths(&mut scene, Some(&path), None, asked).unwrap();
        wall(&mut scene, 3.0);
    }
    rusty_edit::save_to_file(&scene, &path).unwrap();
    let mut editor = EditorUi::new(Default::default());
    editor.set_current_scene_path(Some(path.clone()));
    let ran = rusty_dev::bake::lightmap::Ran::cpu("test");
    editor.dev.lightmap_bake = Some(ActiveBake {
        step: Step::Occlusion {
            job: OcclusionBakeJob::start(&scene, reach(&scene, None)).unwrap(),
            lightmaps: super::Baked { maps: 0, ran },
            probes: Default::default(),
            saved: LightingSave::Written,
            path: path.clone(),
        },
        scene: scene.id(),
        path: Some(path.clone()),
    });
    let mut console = ConsoleLogs::new();
    let context = egui::Context::default();
    while editor.dev.lightmap_bake.is_some() {
        poll(&mut editor, &context, &mut scene, &mut console, &nav);
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    let lines = console.messages.iter().map(|m| m.0.clone()).collect();
    (scene, path, lines)
}

#[test]
fn a_scene_with_stale_sound_paths_gets_new_ones_after_its_occlusion() {
    let (scene, path, lines) = generated("editor_sound.scene", true);
    assert_eq!(scene.sound_paths_out_of_date(), None);
    let mut back = Scene::new();
    rusty_scene::sound_paths::load(&mut back, &path);
    assert_eq!(back.sound_paths, scene.sound_paths, "written");
    assert!(
        lines.iter().any(|l| l.contains("Baked sound paths")),
        "{lines:?}"
    );
    assert!(matches!(scene.lighting_bake_status, BakeStatus::Done(_)));
}

#[test]
fn a_scene_with_none_gets_none() {
    let (scene, path, lines) = generated("editor_no_sound.scene", false);
    assert_eq!(scene.sound_paths, None);
    assert!(!path_of(&path).exists());
    assert!(
        !lines.iter().any(|l| l.contains("sound paths")),
        "{lines:?}"
    );
}
