//! A loaded scene's library in its document: the names its file holds, those its entities
//! use, and (the active scene's) those no file holds yet.

use std::collections::{BTreeMap, BTreeSet};

use rusty_scene::mesh_library::{entity_mesh_users, scene_mesh_users, SceneMesh};
use rusty_scene::runtime::membership::file::SceneFile;
use rusty_scene::{Entity, MaterialAsset, Scene};

use crate::authoring::material::entity_users;
use crate::load::additive::rename_entity_mesh;
use crate::prefab::merge::{rename_entity_material, uniquify};

pub(crate) fn material_users(entity: &Entity) -> Vec<String> {
    let slots = entity.material.iter().flat_map(|m| &m.materials);
    let emitted = entity
        .particles
        .iter()
        .filter_map(|p| p.render.material.as_ref());
    let grown = entity.grass_renderer.iter();
    let grown = grown.filter_map(|g| g.material.as_ref());
    slots.chain(emitted).chain(grown).cloned().collect()
}

type Written<V> = (BTreeMap<String, V>, BTreeMap<String, String>);

/// The names it held, those its entities use, and (active) those no scene holds; with each
/// one's World name.
pub(super) fn file_materials(
    scene: &Scene,
    file: &SceneFile,
    entities: &mut [Entity],
    (members, active): (&BTreeSet<u32>, bool),
) -> Written<MaterialAsset> {
    let used = entities.iter().flat_map(material_users);
    let library = &*scene.materials;
    let mut owned = owned_names(scene, SceneFile::materials);
    owned.extend(used_elsewhere(scene, members, active, |id| {
        let (material, particles) = (scene.world.material(id), scene.world.particles(id));
        let grass = scene.world.grass_renderer(id);
        let effects = (particles.as_deref(), grass.as_deref());
        let named = entity_users(id, material.as_deref(), effects);
        named.into_iter().map(|(_, key)| key).collect()
    }));
    let (out, names) = file_library(library, &file.materials(), used, &owned, active);
    let renames = renamed(&names);
    for entity in entities {
        rename_entity_material(entity, &renames);
    }
    (out, names)
}

fn renamed(names: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    let moved = names.iter().filter(|(world, file)| world != file);
    moved.map(|(w, f)| (w.clone(), f.clone())).collect()
}

pub(super) fn file_meshes(
    scene: &Scene,
    file: &SceneFile,
    entities: &mut [Entity],
    (members, active): (&BTreeSet<u32>, bool),
) -> Written<SceneMesh> {
    let used: Vec<String> = entities
        .iter()
        .flat_map(entity_mesh_users)
        .map(str::to_string)
        .collect();
    let mut owned = owned_names(scene, SceneFile::meshes);
    owned.extend(used_elsewhere(scene, members, active, |id| {
        let (mesh, collider) = (scene.world.mesh(id), scene.world.collider(id));
        let grass = scene.world.grass_renderer(id);
        let used = scene_mesh_users(mesh.as_deref(), collider.as_deref(), grass.as_deref());
        used.map(str::to_string).collect()
    }));
    let (out, names) = file_library(&scene.meshes, &file.meshes(), used, &owned, active);
    let renames = renamed(&names);
    for entity in entities {
        rename_entity_mesh(entity, &renames);
    }
    (out, names)
}

/// Another scene's entity uses it: no orphan of the active scene, whichever file saves first.
fn used_elsewhere(
    scene: &Scene,
    members: &BTreeSet<u32>,
    active: bool,
    names: impl Fn(u32) -> Vec<String>,
) -> BTreeSet<String> {
    let ids = scene.world.ids().iter().copied();
    let others = ids.filter(|id| active && !members.contains(id));
    others.flat_map(names).collect()
}

fn owned_names(
    scene: &Scene,
    names: impl Fn(&SceneFile) -> BTreeMap<String, String>,
) -> BTreeSet<String> {
    let files = scene.loaded.handles().into_iter();
    let files = files.filter_map(|h| scene.loaded.file(h));
    files.flat_map(|f| names(f).into_keys()).collect()
}

fn file_library<V: Clone>(
    library: &BTreeMap<String, V>,
    held: &BTreeMap<String, String>,
    used: impl IntoIterator<Item = String>,
    owned: &BTreeSet<String>,
    active: bool,
) -> (BTreeMap<String, V>, BTreeMap<String, String>) {
    let mut out = BTreeMap::new();
    let mut renames = held.clone();
    for (world, file) in held {
        if let Some(value) = library.get(world) {
            out.insert(file.clone(), value.clone());
        }
    }
    let orphans = library
        .keys()
        .filter(|k| active && !owned.contains(*k))
        .cloned();
    for world in used.into_iter().chain(orphans) {
        if renames.contains_key(&world) {
            continue;
        }
        let Some(value) = library.get(&world) else {
            continue;
        };
        let name = match out.contains_key(&world) {
            false => world.clone(),
            true => uniquify(&out, &world),
        };
        out.insert(name.clone(), value.clone());
        renames.insert(world, name);
    }
    // Only those written: a held name the library no longer has is no longer the file's.
    renames.retain(|world, _| library.contains_key(world));
    (out, renames)
}

#[cfg(test)]
#[path = "library_tests.rs"]
mod tests;
