use std::collections::BTreeSet;

use super::additive::join_prepared;
use super::prepare::PreparedScene;
use super::swap_in_prepared;
use crate::serialize::to_scene_data;
use rusty_components::mesh::MeshData;
use rusty_components::MeshRevision;
use rusty_scene::Scene;

fn triangle(size: f32) -> MeshData {
    MeshData {
        positions: vec![[0.0; 3], [size, 0.0, 0.0], [0.0, size, 0.0]],
        indices: vec![0, 1, 2],
        ..MeshData::default()
    }
}

/// A level drawing its own `"Tri"`, staged ahead of its load.
fn staged_level() -> PreparedScene {
    let mut level = Scene::new();
    level.define_mesh("Tri", triangle(2.0)).unwrap();
    let id = level.add_entity("Tri".into());
    crate::mesh::set_shared_mesh(&mut level, id, "Tri").unwrap();
    let mut prepared = PreparedScene::from_data(to_scene_data(&level), "rusty_none/level.scene");
    prepared.stage();
    prepared
}

/// The live scene's own `"Tri"`, made while the level was staged, and its revision.
fn defined_meanwhile() -> (Scene, MeshRevision) {
    let mut live = Scene::new();
    live.define_mesh("Tri", triangle(1.0)).unwrap();
    let shown = live.meshes["Tri"].revision;
    (live, shown)
}

/// The renderer keeps the newest upload of a library mesh's name, deleted or not, so the
/// level's own has to be newer than `shown`.
fn assert_outranks(live: &Scene, shown: MeshRevision) {
    let entry = &live.meshes["Tri"];
    assert!(entry.revision > shown);
    assert_eq!(entry.data.positions[1][0], 2.0);
    let id = live.find_entity_by_name("Tri").unwrap();
    let mesh = live.world.mesh(id).unwrap();
    assert_eq!(mesh.revision, entry.revision, "its users draw the newest");
    assert_eq!(mesh.vertices[1].position[0], 2.0);
}

#[test]
fn a_mesh_defined_while_its_successor_was_staged_does_not_outrank_it() {
    let prepared = staged_level();
    let (mut live, shown) = defined_meanwhile();
    swap_in_prepared(&mut live, prepared, &BTreeSet::new()).unwrap();
    assert_outranks(&live, shown);
}

#[test]
fn a_mesh_made_and_deleted_while_a_level_was_staged_does_not_outrank_it() {
    let prepared = staged_level();
    let (mut live, shown) = defined_meanwhile();
    live.delete_mesh("Tri", false).unwrap();
    swap_in_prepared(&mut live, prepared, &BTreeSet::new()).unwrap();
    assert_outranks(&live, shown);
}

#[test]
fn a_mesh_made_and_deleted_while_an_additive_scene_was_staged_does_not_outrank_it() {
    let prepared = staged_level();
    let (mut live, shown) = defined_meanwhile();
    live.delete_mesh("Tri", false).unwrap();
    join_prepared(&mut live, prepared);
    assert_outranks(&live, shown);
}
