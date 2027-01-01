pub mod additive;
pub mod prepare;

#[cfg(test)]
mod dead_entry_tests;
#[cfg(test)]
mod load_tests;
#[cfg(test)]
mod renumber_tests;
#[cfg(test)]
mod repin_tests;
#[cfg(test)]
mod staged_mesh_tests;
#[cfg(test)]
mod stale_ids_tests;
#[cfg(test)]
mod swap_refs_tests;

use std::collections::{BTreeMap, BTreeSet};

use crate::serialize::{adopt, apply_rehydrated};
use prepare::PreparedScene;
use rusty_components::EntityRefs;
use rusty_scene::runtime::renumber::Moves;
use rusty_scene::serialize::{RehydratedScene, SceneData};
use rusty_scene::{Entity, MaterialAsset, Scene};

/// Test hook: this crate's tests and the root package's `tests/` call it; a live load calls
/// `swap_in_prepared`.
pub fn swap_in(
    scene: &mut Scene,
    data: SceneData,
    path: &str,
    survivors: &BTreeSet<u32>,
) -> Result<(), String> {
    swap_in_prepared(scene, PreparedScene::from_data(data, path), survivors)
}

pub fn swap_in_prepared(
    scene: &mut Scene,
    prepared: PreparedScene,
    survivors: &BTreeSet<u32>,
) -> Result<(), String> {
    let PreparedScene {
        path,
        document,
        sidecars,
        baked_navmesh: _, // taken before the swap, by `app::scene_load::activate`
        staged,
    } = prepared;
    let carried: Vec<Entity> = scene
        .entity_ids()
        .into_iter()
        .filter(|id| survivors.contains(id))
        .filter_map(|id| scene.world.entity_document(id))
        .collect();
    let materials = carried_materials(scene, &carried);
    let meshes = carried_meshes(scene, &carried);
    let decals = scene.take_persistent_decals(survivors);
    let mut ragdolls = std::mem::take(&mut scene.ragdolls);
    ragdolls.retain(|id| survivors.contains(&id));
    let moved = take_incoming(scene, (document, staged), survivors);
    scene.ragdolls = ragdolls;
    for mut entity in carried {
        if entity.parent_id.is_some_and(|p| !survivors.contains(&p)) {
            entity.parent_id = None;
        }
        // A survivor's reference into the outgoing scene goes: that id may now be an incoming one.
        entity.forget(&|r| !survivors.contains(&r));
        scene.world.insert_entity(entity);
    }
    for (name, material) in materials {
        scene.materials.entry(name).or_insert(material);
    }
    for (name, mesh) in meshes {
        scene.meshes.entry(name).or_insert(mesh);
    }
    scene.sync_scene_meshes();
    scene.reset_loaded_keeping(survivors);
    rusty_scene::streaming::Streaming::on_single_load(scene, &path, survivors);
    scene.cameras.retain(|id| survivors.contains(&id));
    scene.pending_destroy.retain(|id| survivors.contains(id));
    scene.land_persistent_decals(decals);
    scene.renew_id();
    rusty_scene::nav_settings::apply_navmesh(scene, sidecars.navmesh);
    rusty_scene::sound_paths::apply(scene, sidecars.sound);
    let loaded = rusty_scene::lighting::io::apply_lighting_sidecar(scene, sidecars.lighting);
    scene.renumber_sidecars(&moved);
    loaded
}

fn take_incoming(
    scene: &mut Scene,
    (mut document, staged): (RehydratedScene, Option<Box<Scene>>),
    survivors: &BTreeSet<u32>,
) -> Moves {
    // Before the move: a moved id is chosen past the file's, where a dead entry may sit.
    match &staged {
        Some(_) => _ = crate::serialize::retain_held_lightmaps(document.data_mut()), // said
        None => crate::serialize::drop_dead_lightmaps(document.data_mut()),
    }
    let moved = make_room(document.data_mut(), survivors);
    match staged.filter(|_| moved.is_empty()) {
        Some(staged) => adopt(scene, *staged),
        None => apply_rehydrated(scene, document),
    }
    moved
}

fn carried_materials(scene: &Scene, carried: &[Entity]) -> BTreeMap<String, MaterialAsset> {
    let names = carried
        .iter()
        .flat_map(crate::authoring::material::entity_keys);
    let found = names.filter_map(|n| {
        let asset = scene.materials.get(&n)?.clone();
        Some((n, asset))
    });
    found.collect()
}

fn carried_meshes(scene: &Scene, carried: &[Entity]) -> rusty_scene::mesh_library::MeshLibrary {
    use rusty_scene::mesh_library::entity_mesh_users;
    let names = carried.iter().flat_map(entity_mesh_users);
    let found = names.filter_map(|n| Some((n.to_string(), scene.meshes.get(n)?.clone())));
    found.collect()
}

/// Moves the incoming ids, never a survivor's: scripts and the UI event system hold those.
pub(crate) fn make_room(data: &mut SceneData, taken: &BTreeSet<u32>) -> Moves {
    let moves = Moves::out_of_the_way(data, taken);
    renumber(data, &moves);
    moves
}

/// Moves the document's ids as `moves` says, and every field naming one follows.
pub(crate) fn renumber(data: &mut SceneData, moves: &Moves) {
    data.next_entity_id = moves.next_id();
    if !moves.is_empty() {
        let remap = |id: u32| moves.to(id);
        for entity in &mut data.entities {
            entity.id = remap(entity.id);
            entity.parent_id = entity.parent_id.map(remap);
            for child in &mut entity.children {
                *child = remap(*child);
            }
            entity.remap_refs(&|r| Some(remap(r)));
        }
    }
    moves.rename_document(data);
}
