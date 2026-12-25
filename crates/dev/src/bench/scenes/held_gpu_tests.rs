//! The GPU memory rows of a scene that traces rays and casts a shadow.

use glam::Vec3;
use rusty_components::{LightComponent, LightType, SsrTracing};
use rusty_scene::create::{create_entity, default_post_processing, Primitive};
use rusty_scene::Scene;

use super::super::measure;
use super::*;

fn level() -> Scene {
    let mut scene = Scene::new();
    for (kind, at) in [(Primitive::Plane, Vec3::ZERO), (Primitive::Box, Vec3::Y)] {
        let id = create_entity(&mut scene, "Solid", Some(kind));
        if let Some(mut t) = scene.world.transform_mut(id) {
            t.position = at;
        }
        scene.world.set_static(id, true);
    }
    let cam = scene.add_entity("Cam".into());
    scene.world.set_camera(cam, Some(Default::default()));
    let mut volume = default_post_processing();
    (volume.ssr.active, volume.ssr.tracing) = (true, SsrTracing::Mixed);
    scene.world.set_post_processing(cam, Some(volume));
    let sun = scene.add_entity("Sun".into());
    let light = LightComponent {
        light_type: LightType::Directional,
        cast_shadows: true,
        ..rusty_edit::authoring::default_light()
    };
    scene.world.set_light(sun, Some(light));
    scene
}

#[test]
fn gpu_what_holds_the_memory_adds_up_and_other_is_under_a_tenth() {
    let root = rusty_test_support::temp::dir().join(format!("held_{}", std::process::id()));
    std::fs::create_dir_all(root.join("assets/scenes")).unwrap();
    let path = root.join("assets/scenes/a.scene");
    rusty_edit::save_to_file(&level(), &path.to_string_lossy()).unwrap();
    let opts = Options {
        size: (640, 360),
        ..Options::default()
    };
    let settings = ProjectSettings::default();
    let (mut harness, _) = load(&root.join("out"), &root, "a", settings, opts).unwrap();
    measure(&mut harness, 3);
    let Some(renderer) = harness.renderer() else {
        return;
    };
    let mut report = SceneReport::default();
    push_gpu_memory(&mut report, renderer);

    let held = |r: &&report::Row| r.metric.starts_with("gpu_held.");
    let rows: Vec<_> = report.rows.iter().filter(held).collect();
    let sum: f64 = rows.iter().map(|r| r.avg).sum();
    let at = |name: &str| report.row(name).expect("a row").avg;
    let allocated = at("gpu_allocated_mb");
    // Each row and the total are rounded to 0.1.
    let slack = 0.05 * (rows.len() + 1) as f64;
    assert!((sum - allocated).abs() <= slack, "{sum} vs {allocated}");
    for name in ["screen", "shadows", "ray_tree"] {
        assert!(at(&format!("gpu_held.{name}_mb")) > 0.0, "{name}: {rows:?}");
    }
    // A scene this small rounds its hardware structures to `0.0`: read in bytes.
    if renderer.frame_counters.ray_tree_hardware > 0 {
        let gpu = rusty_render::gpu_memory(&renderer.device).expect("reported above");
        let built = |r: &(&str, u64)| r.0 == "ray_structures" && r.1 > 0;
        assert!(gpu.held.iter().any(built), "{:?}", gpu.held);
    }
    let other = at("gpu_held.other_mb");
    assert!(other < 0.1 * allocated, "{other} of {allocated}");
    let largest = report.rows.iter();
    let largest = largest.filter(|r| r.metric.starts_with("gpu_largest."));
    assert_eq!(largest.count(), 5, "{:?}", report.rows);
}
