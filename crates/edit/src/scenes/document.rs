//! One of several loaded scenes' document: its members under the file's ids and names. A
//! reference to another scene's entity is not written (Unity's rule).

use std::collections::{BTreeMap, BTreeSet};

use rusty_components::EntityRefs;
use rusty_scene::lighting::lightmap_set::LightmapSet;
use rusty_scene::lighting::occlusion::OcclusionData;
use rusty_scene::serialize::SceneData;
use rusty_scene::{Entity, Scene};

use super::library::{file_materials, file_meshes};
use rusty_scene::runtime::membership::file::SceneFile;
use rusty_scene::runtime::membership::SceneSettings;

pub(crate) struct Document {
    pub data: SceneData,
    pub ids: BTreeMap<u32, u32>,
    pub next_written: u32,
    pub dropped: Vec<String>,
    /// World name to file name, each library entry written.
    pub materials: BTreeMap<String, String>,
    pub meshes: BTreeMap<String, String>,
}

pub(crate) fn document(scene: &Scene, handle: u32) -> Option<Document> {
    let file = scene.loaded.file(handle)?;
    let members = scene.members(Some(handle));
    let held: BTreeSet<u32> = members.iter().copied().collect();
    let mut entities = saved(scene, &members, file);
    let dropped = crossing(scene, &entities, &held);
    let order: Vec<u32> = entities.iter().map(|e| e.id).collect();
    let (ids, next_written) = file.file_ids(&order);
    let to = |id: u32| ids.get(&id).copied();
    let selected = scene.selected_entity_id.and_then(to);
    let lightmaps = members_lightmaps(scene, handle, &entities);
    renumber(&mut entities, &ids);
    let active = handle == scene.loaded.active();
    let (materials, material_names) = file_materials(scene, file, &mut entities, (&held, active));
    let (meshes, mesh_names) = file_meshes(scene, file, &mut entities, (&held, active));
    let settings = settings_of(scene, handle, active);
    let carried = file.carried.as_deref();
    let rest = Rest::of(scene, handle, carried, || {
        own_lightmaps(lightmaps, &ids, next_written)
    });
    let data = SceneData {
        entities,
        next_entity_id: next_written,
        selected_entity_id: selected.or(carried.and_then(|c| c.selected_entity_id)),
        skybox_path: settings.skybox_path,
        skybox: settings.skybox,
        ambient_color: settings.ambient_color,
        ambient_intensity: settings.ambient_intensity,
        ambient: settings.ambient,
        nav_settings: settings.nav_settings,
        fog: settings.fog,
        sky: settings.sky,
        layers: rest.layers,
        collision_matrix: rest.collision_matrix,
        materials,
        meshes,
        probes: rest.probes,
        reflection_probes: rest.reflection_probes,
        lightmaps: rest.lightmaps,
        lighting_settings: settings.lighting_settings,
        room_reverb: settings.room_reverb,
        sound_propagation: settings.sound_propagation,
    };
    Some(Document {
        data,
        ids,
        next_written,
        dropped,
        materials: material_names,
        meshes: mesh_names,
    })
}

fn settings_of(scene: &Scene, handle: u32, active: bool) -> SceneSettings {
    match (active, scene.loaded.kept_settings(handle)) {
        (false, Some(kept)) => kept.clone(),
        _ => scene.settings(),
    }
}

/// The file's own first, in their order.
fn saved(scene: &Scene, members: &[u32], file: &SceneFile) -> Vec<Entity> {
    let documents = members
        .iter()
        .filter_map(|&id| scene.world.saved_document(id));
    let mut entities: Vec<Entity> = documents.collect();
    crate::prefab::live::write_overrides(&mut entities);
    rusty_scene::skeleton::strip_bones(&mut entities);
    entities.sort_by_key(|e| !file.holds(e.id));
    entities
}

struct Rest {
    layers: rusty_scene::LayerRegistry,
    collision_matrix: rusty_scene::CollisionMatrix,
    probes: rusty_scene::lighting::probe::ProbeVolume,
    reflection_probes: rusty_scene::lighting::reflection_probe::ReflectionProbeSet,
    lightmaps: LightmapSet,
}

impl Rest {
    /// Each scene's probes are its own set, live in the World (`Scene::probes_of`).
    fn of(
        scene: &Scene,
        handle: u32,
        carried: Option<&SceneData>,
        own: impl FnOnce() -> LightmapSet,
    ) -> Self {
        let mut rest = Self::kept(scene, carried, own);
        if let Some((light, reflection)) = scene.probes_of(handle) {
            (rest.probes, rest.reflection_probes) = (light.clone(), reflection.clone());
        }
        rest
    }

    fn kept(scene: &Scene, carried: Option<&SceneData>, own: impl FnOnce() -> LightmapSet) -> Self {
        match carried {
            Some(c) => Self {
                layers: c.layers.clone(),
                collision_matrix: c.collision_matrix.clone(),
                probes: c.probes.clone(),
                reflection_probes: c.reflection_probes.clone(),
                lightmaps: own(),
            },
            None => Self {
                layers: scene.layers.clone(),
                collision_matrix: scene.collision_matrix.clone(),
                probes: scene.probes.clone(),
                reflection_probes: scene.reflection_probes.clone(),
                lightmaps: own(),
            },
        }
    }
}

fn renumber(entities: &mut [Entity], ids: &BTreeMap<u32, u32>) {
    let to = |id: u32| ids.get(&id).copied();
    for entity in entities {
        entity.id = ids[&entity.id];
        entity.parent_id = entity.parent_id.and_then(to);
        entity.children = entity.children.iter().filter_map(|&c| to(c)).collect();
        entity.remap_refs(&to);
    }
}

/// The parts holding the members' entries and the scene's own, pages from 0, filtered to the
/// members, so another scene's World ids never reach it, nor collide with a member's file id.
fn members_lightmaps(scene: &Scene, handle: u32, entities: &[Entity]) -> LightmapSet {
    let ids: BTreeSet<u32> = entities.iter().map(|e| e.id).collect();
    let mut set = scene.lightmaps.for_document(&ids, Some(handle));
    set.keep_only(&ids);
    set
}

fn own_lightmaps(set: LightmapSet, ids: &BTreeMap<u32, u32>, next: u32) -> LightmapSet {
    let moves = rusty_scene::runtime::renumber::Moves::to_file(ids, next);
    if moves.is_empty() {
        return set;
    }
    set.remap(&moves).unwrap_or_else(|| {
        log::warn!(
            "[Scene] a scene's lightmaps are not written: two of its entities' ids \
             collide in the file; Generate Lighting again"
        );
        LightmapSet::default()
    })
}

/// The first scene's PVS under the file's ids, its members' objects only, as its lightmaps.
pub(crate) fn own_occlusion(
    scene: &Scene,
    handle: u32,
    (ids, next): (&BTreeMap<u32, u32>, u32),
) -> Option<OcclusionData> {
    let data = scene.pvs_of(handle)?.as_deref()?;
    let members: BTreeSet<u32> = ids.keys().copied().collect();
    let moves = rusty_scene::runtime::renumber::Moves::to_file(ids, next);
    let own = data.keep_only(&members).and_then(|kept| kept.remap(&moves));
    if own.is_none() {
        log::warn!(
            "[Scene] the first scene's occlusion is not written: its ids collide in the file; \
             Generate Lighting again"
        );
    }
    own
}

fn crossing(scene: &Scene, entities: &[Entity], held: &BTreeSet<u32>) -> Vec<String> {
    let name = |id: u32| {
        scene
            .world
            .name(id)
            .map(|n| n.to_string())
            .unwrap_or_default()
    };
    let mut out = Vec::new();
    for entity in entities {
        entity.each_ref(&mut |field, target| {
            if held.contains(&target) || !scene.world.contains(target) {
                return;
            }
            let there = scene.member_path(target, None).unwrap_or_default();
            out.push(format!(
                "'{}' ({}) {field} names '{}' ({target}) in '{there}'",
                name(entity.id),
                entity.id,
                name(target),
            ));
        });
    }
    out
}
