use super::super::super::session::Session;

use rusty_scene::create::{create_entity, Primitive};
use rusty_scene::Scene;

/// One box at (15, 0, 5) and an empty at the origin, saved as `city.scene` in a temp dir.
fn city() -> (std::path::PathBuf, String) {
    let dir = rusty_test_support::temp::dir();
    let mut scene = Scene::new();
    let id = create_entity(&mut scene, "Box", Some(Primitive::Box));
    scene.world.transform_mut(id).unwrap().position = glam::Vec3::new(15.0, 0.0, 5.0);
    create_entity(&mut scene, "Spawn", None);
    let path = dir.join("city.scene").to_string_lossy().into_owned();
    rusty_edit::save_to_file(&scene, &path).unwrap();
    (dir, path)
}

#[test]
fn split_scene_takes_a_number_or_a_table_and_returns_the_manifest() {
    let (dir, path) = city();
    let mut s = Session::new("").expect("an empty session boots");
    let manifest = dir.join("city.world.json").to_string_lossy().into_owned();
    let line = format!("Editor.SplitScene({path:?}, 10)");
    assert_eq!(s.command(&line).unwrap(), manifest);
    assert!(dir.join("city_1_0_0.scene").is_file());
    assert!(dir.join("city_base.scene").is_file());
    let line = format!("Editor.SplitScene({path:?}, {{x = 100, y = 10, z = 100}})");
    assert_eq!(s.command(&line).unwrap(), manifest);
    assert!(dir.join("city_0_0_0.scene").is_file());
}

#[test]
fn split_scene_errors_reach_the_console_as_errors() {
    let (dir, path) = city();
    let mut s = Session::new("").expect("an empty session boots");
    for cell in ["0", "-5", "{x = 1, y = 1}", "'big'"] {
        let line = format!("Editor.SplitScene({path:?}, {cell})");
        let refused = s.command(&line).unwrap_err();
        assert!(refused.contains("Editor.SplitScene"), "{cell}: {refused}");
    }
    let missing = dir.join("nowhere.scene").to_string_lossy().into_owned();
    let refused = s
        .command(&format!("Editor.SplitScene({missing:?}, 10)"))
        .unwrap_err();
    assert!(refused.contains("Editor.SplitScene"), "{refused}");
}
