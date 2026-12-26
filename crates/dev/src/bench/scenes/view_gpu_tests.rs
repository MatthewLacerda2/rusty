use rusty_components::CameraComponent;
use rusty_scene::Scene;

use super::*;

#[test]
fn gpu_a_named_view_is_benched_alone_and_reports_apart() {
    let root = rusty_test_support::temp::dir().join(format!("view_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("assets/scenes")).unwrap();
    let mut scene = Scene::new();
    for name in ["Far", "Near"] {
        let id = scene.add_entity(name.into());
        scene.world.set_camera(id, Some(CameraComponent::default()));
    }
    let path = root.join("assets/scenes/two.scene");
    rusty_edit::save_to_file(&scene, &path.to_string_lossy()).unwrap();
    let opts = Options {
        size: (64, 64),
        warmup: 1,
        frames: 2,
        runs: 1,
        warm: false,
        ..Options::default()
    };
    let extra = Extra {
        view: Some("Near".into()),
        ..Extra::default()
    };
    let out = report::view_dir(&root.join("out"), "Near");
    let one = bench(&root, "two", ProjectSettings::default(), &out, opts, &extra).unwrap();
    let labels: Vec<&str> = one.views.iter().map(|k| k.label.as_str()).collect();
    assert_eq!(labels, ["camera Near"]);
    assert_eq!(one.measured, 2, "that view's frames alone");
    assert!(root.join("out/view/Near/two.json").is_file());
}
