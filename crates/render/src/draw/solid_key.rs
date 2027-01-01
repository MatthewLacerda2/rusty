use super::batch::{BatchKey, RecordTraits};
use super::materials::entity_params;
use crate::gpu::pipelines::surface::SurfaceShaders;
use crate::gpu::pipelines::Facing;
use crate::scene::{MeshHandle, Variant};
use crate::{MaterialData, Renderer};
use rusty_components::MaterialAsset;
use rusty_scene::{Scene, SceneId};

/// Whether a surface shader reads the opaque copy itself (`scene_behind`).
pub(crate) fn shows_behind(surfaces: &SurfaceShaders, pipeline: usize) -> bool {
    let layout = surfaces.params(pipeline);
    layout.is_some_and(|l| l.behind().is_some())
}

impl Renderer {
    pub(crate) fn slot_key(
        &mut self,
        scene: &Scene,
        id: u32,
        (slot, indices): (usize, std::ops::Range<u32>),
        (world, mesh): (glam::Mat4, MeshHandle),
    ) -> (BatchKey, bool) {
        let entry = scene.material_entry_at(id, slot);
        let material = entry.map(|(_, asset)| asset);
        let variant = match scene.world.has_light(id) {
            true => Variant::Unlit,
            false => Variant::Lit,
        };
        let shader = material.and_then(|m| m.shader.as_deref());
        let pipeline = self.surface_shaders.pipeline_id(&self.device, shader);
        let (record, traits) = self.material_record(scene.id(), entry, (variant, pipeline));
        let key = BatchKey {
            pipeline,
            facing: Facing::of_material(world, material),
            mesh,
            indices: indices.into(),
            material: self.material_index(
                scene.id(),
                entry,
                pipeline,
                entity_params(scene, id, slot),
            ),
            record,
            traits,
            bone_base: 0,
            depth_only: false,
            ground: scene.world.has_grass_renderer(id),
            emitter: None,
        };
        (key, material.is_some_and(MaterialAsset::is_transparent))
    }

    pub(crate) fn material_record(
        &mut self,
        scene: SceneId,
        material: Option<(&str, &MaterialAsset)>,
        (variant, pipeline): (Variant, usize),
    ) -> (u32, RecordTraits) {
        let asset = material.map(|(_, asset)| asset);
        let record = self.variant_record(variant, asset);
        let name = material.map(|(key, _)| key);
        let slot = self.retained.records.slot((scene, name, variant), record);
        let mut traits = RecordTraits::of(&record);
        // Not in its record: the surface still blends, keeping its alpha.
        traits.uses_opaque |= asset.is_some_and(MaterialAsset::is_transparent)
            && shows_behind(&self.surface_shaders, pipeline);
        (slot, traits)
    }

    pub(crate) fn variant_record(
        &self,
        variant: Variant,
        material: Option<&MaterialAsset>,
    ) -> MaterialData {
        self.with_map_channels(variant.record(material), material)
    }
}
