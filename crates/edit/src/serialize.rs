//! stored-format: the scene document (`SceneData`), World <-> serde

use crate::authoring::material::fold_pending;
use rusty_scene::lighting::lightmap_set::LightmapSet;
use rusty_scene::serialize::{RehydratedScene, SceneData};
use rusty_scene::{Entity, Scene};
use std::collections::BTreeSet;

pub fn to_scene_data(scene: &Scene) -> SceneData {
    SceneRest::of(scene).finish(scene.world.collect_documents())
}

pub struct SceneRest {
    data: SceneData,
}

impl SceneRest {
    pub fn of(scene: &Scene) -> Self {
        Self {
            data: SceneData {
                entities: Vec::new(),
                next_entity_id: rusty_scene::skeleton::saved_next_id(scene),
                selected_entity_id: scene.selected_entity_id,
                skybox_path: scene.skybox_path.clone(),
                ambient_color: scene.ambient_color,
                ambient_intensity: scene.ambient_intensity,
                ambient: scene.ambient,
                nav_settings: scene.nav_settings.clone(),
                fog: scene.fog,
                sky: scene.sky,
                layers: scene.layers.clone(),
                collision_matrix: scene.collision_matrix.clone(),
                materials: (*scene.materials).clone(),
                meshes: scene.meshes.clone(),
                probes: scene.probes.clone(),
                reflection_probes: scene.reflection_probes.clone(),
                lightmaps: (*scene.lightmaps).clone(),
                lighting_settings: scene.lighting_settings,
            },
        }
    }

    pub fn finish(self, mut entities: Vec<Entity>) -> SceneData {
        crate::prefab::live::write_overrides(&mut entities);
        rusty_scene::skeleton::strip_bones(&mut entities);
        let mut data = self.data;
        let ids: BTreeSet<u32> = entities.iter().map(|e| e.id).collect();
        data.lightmaps = data.lightmaps.for_document(&ids, None);
        data.entities = entities;
        data
    }
}

/// Both writers' set: only `document`'s entities, as a later load may hand any other id out.
pub(crate) fn file_lightmaps(scene: &Scene, document: &[Entity]) -> LightmapSet {
    let ids: BTreeSet<u32> = document.iter().map(|e| e.id).collect();
    scene.lightmaps.for_document(&ids, None)
}

/// Silent, for `io::has_unsaved_edits`; returns the dropped ids.
pub(crate) fn retain_held_lightmaps(data: &mut SceneData) -> Vec<u32> {
    let ids: BTreeSet<u32> = data.entities.iter().map(|e| e.id).collect();
    let dead: Vec<u32> = data
        .lightmaps
        .entries()
        .map(|e| e.entity)
        .filter(|id| !ids.contains(id))
        .collect();
    if !dead.is_empty() {
        data.lightmaps.retain(|id| ids.contains(&id));
    }
    dead
}

/// A Play load runs it before `load::make_room` moves ids.
pub(crate) fn drop_dead_lightmaps(data: &mut SceneData) {
    let dead = retain_held_lightmaps(data);
    if dead.is_empty() {
        return;
    }
    log::warn!(
        "[Lighting] the scene file's lightmaps name {} entities it does not hold ({dead:?}): \
         dropped; the next Save or Generate Lighting writes the file without them",
        dead.len()
    );
}

pub fn apply_scene_data(scene: &mut Scene, data: SceneData) {
    apply_rehydrated(scene, RehydratedScene::new(data));
    // No survivor: a focus naming the old World goes.
    scene.loaded.origin.focus = None;
}

pub fn apply_rehydrated(scene: &mut Scene, mut document: RehydratedScene) {
    drop_dead_lightmaps(document.data_mut());
    apply(scene, document, true);
}

pub fn apply_world_data(scene: &mut Scene, data: SceneData) {
    let document = RehydratedScene::adopting(data, &mut scene.world);
    apply(scene, document, false);
}

fn take_materials(scene: &mut Scene, data: &mut SceneData) {
    scene.materials = std::mem::take(&mut data.materials).into();
    for entity in &mut data.entities {
        if let Some(pending) = entity.pending_material.take() {
            if let Some(reference) = &entity.material {
                fold_pending(&mut scene.materials, reference.first(), pending);
            }
        }
    }
}

fn drop_old_world(scene: &mut Scene) {
    scene.world.clear();
    scene.reset_loaded();
    // A load is no edit.
    scene.forget_edits();
    scene.shader_overrides.clear_all();
    scene.ragdolls = Default::default();
    // Persistent decals: a Play load took them out first; Stop's restore puts its own back.
    scene.clear_decals(false);
    #[cfg(feature = "dev")]
    scene.drop_bake_request("another scene was loaded");
    if !scene.is_playing() {
        scene.debug_lines = Default::default();
    }
}

/// A document's ids may name old ones: every camera entity's entry goes.
fn insert_entities(
    scene: &mut Scene,
    entities: Vec<rusty_components::Entity>,
    next_id: u32,
    from_disk: bool,
) {
    for entity in entities {
        scene.world.insert_entity(entity);
    }
    scene.world.bump_next_id(next_id);
    let world = &scene.world;
    scene.cameras.retain(|id| !from_disk && world.contains(id));
}

fn apply(scene: &mut Scene, document: RehydratedScene, from_disk: bool) {
    let (mut data, read_at, mut imports) = document.into_parts();
    scene.mesh_reads.at = read_at;

    take_materials(scene, &mut data);
    rusty_scene::mesh_library::put_back(std::mem::take(&mut data.meshes), &mut scene.meshes);

    let bone_parents = rusty_scene::skeleton::take_bone_parents(&mut data.entities);
    let bone_refs = rusty_scene::skeleton::take_bone_refs(&mut data.entities);
    drop_old_world(scene);
    insert_entities(
        scene,
        std::mem::take(&mut data.entities),
        data.next_entity_id,
        from_disk,
    );
    scene.selected_entity_id = data.selected_entity_id;
    scene.skybox_path = data.skybox_path;
    scene.ambient_color = data.ambient_color;
    scene.ambient_intensity = data.ambient_intensity;
    scene.ambient = crate::authoring::environment::held_ambient(data.ambient);
    scene.nav_settings = data.nav_settings;
    scene.fog = data.fog;
    scene.sky = crate::authoring::environment::held_sky(data.sky);
    data.layers.normalize();
    scene.layers = data.layers;
    scene.collision_matrix = data.collision_matrix;
    scene.probes = data.probes;
    scene.reflection_probes = data.reflection_probes;
    scene.reflection_probes.hold();
    scene.inspected_reflection_probe = None;
    scene.lightmaps = data.lightmaps.into();
    scene.lighting_settings = data.lighting_settings;
    scene.lighting_settings.reflections.clamp();
    let lightmaps = &mut scene.lighting_settings.lightmaps;
    *lightmaps = lightmaps.sanitized();

    // Before prefab propagation, which rebuilds a linked skinned entity and drops bone overrides.
    scene.hang_on_skeletons(bone_parents, bone_refs);

    // Held before the collider AABBs are updated, which read the held shapes.
    if from_disk {
        crate::authoring::fields::hold_world(&mut scene.world);
        scene.meshes = rusty_scene::mesh_library::checked(std::mem::take(&mut scene.meshes));
    }

    scene.update_all_colliders();

    crate::prefab::link::propagate_linked_instances_in(scene, &mut imports);
    scene.sync_scene_meshes();

    for id in scene.world.ids().to_vec() {
        for (dependent, requirement) in
            crate::authoring::dependency::enforce_requirements(&mut scene.world, id)
        {
            log::warn!(
                "[Scene] entity {id}: {dependent:?} requires {requirement:?}; auto-added a default \
                 {requirement:?} (RequireComponent)."
            );
        }
    }
}

#[cfg(test)]
#[path = "serialize_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "geometry_tests.rs"]
mod geometry_tests;
