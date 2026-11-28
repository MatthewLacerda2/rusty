//! The queue's end opens again every scene loaded at its start, the active one kept.

use super::{ask, editor, frames, states};
use rusty_dev::bake::queue::State;

#[test]
fn gpu_the_queue_reopens_every_loaded_scene_and_keeps_the_active_one() {
    let (root, mut editor, mut scene) = editor("editor_queue_loaded_set");
    let path = |name: &str| root.join(name).to_string_lossy().into_owned();
    let (start, a) = (path("start.scene"), path("a.scene"));
    rusty_edit::scenes::load_additive(&mut scene, Some(start.clone()), &a).unwrap();
    let now = scene.set_active_scene(scene.loaded.handle_of(&a).unwrap());
    editor.set_current_scene_path(now);
    ask(&root, &mut scene, &["b.scene"]);
    frames(&mut editor, &mut scene, |e| {
        e.dev.bake_queue.running.is_some()
    });
    frames(&mut editor, &mut scene, |e| {
        e.dev.bake_queue.running.is_none()
    });
    assert_eq!(
        states(&root),
        [State::Done],
        "the queue opened b.scene alone"
    );
    assert!(root.join("b.scene.lightmaps").is_dir());
    let loaded: Vec<String> = scene.loaded.paths(None).into_iter().flatten().collect();
    assert_eq!(loaded, [start, a.clone()]);
    assert_eq!(editor.current_scene_path(), Some(a.clone()));
    assert_eq!(
        scene.loaded.path_of(scene.loaded.active()),
        Some(a.as_str())
    );
    assert!(!rusty_edit::scenes::any_unsaved(&scene), "reopened as read");
}
