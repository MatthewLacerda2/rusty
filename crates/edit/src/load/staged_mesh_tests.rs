use std::collections::BTreeSet;

use super::prepare::PreparedScene;
use super::swap_in_prepared;
use crate::serialize::to_scene_data;
use rusty_components::mesh::MeshData;
use rusty_scene::Scene;

fn triangle(size: f32) -> MeshData {
    MeshData {
        positions: vec![[0.0; 3], [size, 0.0, 0.0], [0.0, size, 0.0]],
        indices: vec![0, 1, 2],
        ..MeshData::default()
    }
}

/// The renderer keeps the newest upload of a library mesh's name: one the old scene defined
/// while the next was staged must not outrank the next scene's.
#[test]
fn a_mesh_defined_while_its_successor_was_staged_does_not_outrank_it() {
    let mut level = Scene::new();
    level.define_mesh("Tri", triangle(2.0)).unwrap();
    let id = level.add_entity("Tri".into());
    crate::mesh::set_shared_mesh(&mut level, id, "Tri").unwrap();
    let mut prepared = PreparedScene::from_data(to_scene_data(&level), "rusty_none/level.scene");
    prepared.stage();

    let mut live = Scene::new();
    live.define_mesh("Tri", triangle(1.0)).unwrap();
    let shown = live.meshes["Tri"].revision;
    swap_in_prepared(&mut live, prepared, &BTreeSet::new()).unwrap();
    let entry = &live.meshes["Tri"];
    assert!(entry.revision > shown);
    assert_eq!(entry.data.positions[1][0], 2.0);
    let mesh = live.world.mesh(id).unwrap();
    assert_eq!(mesh.revision, entry.revision, "its users draw the newest");
}
