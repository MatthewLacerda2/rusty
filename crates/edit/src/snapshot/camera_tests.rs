use crate::snapshot::SceneSnapshot;
use rusty_scene::view_mode::ViewMode;
use rusty_scene::Scene;

fn camera(scene: &mut Scene, name: &str) -> u32 {
    let id = scene.add_entity(name.into());
    scene.world.set_camera(id, Some(Default::default()));
    id
}

#[test]
fn stop_drops_a_play_cameras_mode_and_keeps_an_edit_cameras() {
    let mut scene = Scene::new();
    let kept = camera(&mut scene, "Edit");
    let normals = ViewMode::parse("Normals").unwrap();
    let albedo = ViewMode::parse("Albedo").unwrap();
    scene.cameras.view_modes.set(Some(kept), albedo);
    let snapshot = SceneSnapshot::capture(&scene);
    let spawned = camera(&mut scene, "Play");
    scene.cameras.view_modes.set(Some(spawned), normals);
    snapshot.restore(&mut scene);
    assert_eq!(
        scene.view_mode(Some(kept)),
        albedo,
        "an edit camera's survives"
    );
    let reused = camera(&mut scene, "Later");
    assert_eq!(reused, spawned, "Stop winds the next id back");
    assert_eq!(scene.view_mode(Some(reused)), ViewMode::SHADED);
}

#[test]
fn a_load_drops_a_cameras_mode_whose_id_an_incoming_camera_takes() {
    let mut a = Scene::new();
    let old = camera(&mut a, "A's camera");
    let normals = ViewMode::parse("Normals").unwrap();
    a.cameras.view_modes.set(Some(old), normals);
    a.cameras.view_modes.set(None, normals);
    let mut b = Scene::new();
    let incoming = camera(&mut b, "B's camera");
    assert_eq!(incoming, old, "the files share the id");
    crate::serialize::apply_scene_data(&mut a, crate::serialize::to_scene_data(&b));
    assert_eq!(a.view_mode(Some(incoming)), ViewMode::SHADED);
    assert_eq!(
        a.view_mode(None),
        normals,
        "the Scene view's is the session's"
    );
}
