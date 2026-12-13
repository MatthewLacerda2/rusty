//! A library mesh's revisions only move forward: an entry put
//! back by Stop takes a revision newer than any an entity drew, so the
//! renderer, which keeps the newest upload for a name, uploads its data again.

use crate::SceneSnapshot;
use rusty_components::mesh::MeshData;
use rusty_scene::Scene;

fn triangle(size: f32) -> MeshData {
    MeshData {
        positions: vec![[0.0; 3], [size, 0.0, 0.0], [0.0, size, 0.0]],
        indices: vec![0, 1, 2],
        ..Default::default()
    }
}

fn revision(scene: &Scene, id: u32) -> rusty_components::mesh::MeshRevision {
    scene.world.mesh(id).unwrap().revision
}

#[test]
fn stop_after_a_play_replace_gives_the_next_user_a_newer_revision() {
    let mut scene = Scene::new();
    let (f, g) = (scene.add_entity("F".into()), scene.add_entity("G".into()));
    scene.define_mesh("m", triangle(1.0)).unwrap();
    let snapshot = SceneSnapshot::capture(&scene);
    scene.define_mesh("m", triangle(2.0)).unwrap();
    crate::mesh::set_shared_mesh(&mut scene, f, "m").unwrap();
    let uploaded = revision(&scene, f);
    snapshot.restore(&mut scene);
    crate::mesh::set_shared_mesh(&mut scene, g, "m").unwrap();
    assert!(
        revision(&scene, g) > uploaded,
        "Play's buffers are not reused"
    );
    let mesh = scene.world.mesh(g).unwrap();
    assert_eq!(
        mesh.vertices[1].position,
        [1.0, 0.0, 0.0],
        "draws the edit data"
    );
}

#[test]
fn an_unchanged_entry_put_back_keeps_its_revision() {
    let mut scene = Scene::new();
    scene.define_mesh("m", triangle(1.0)).unwrap();
    let before = scene.meshes["m"].revision;
    let library = scene.meshes.clone();
    rusty_scene::mesh_library::put_back(library, &mut scene.meshes);
    assert_eq!(scene.meshes["m"].revision, before, "nothing to re-upload");
}
