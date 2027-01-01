use std::collections::BTreeSet;

use super::inputs::{Dirty, Inputs, LibraryEdits, RendererInputs};
use super::object::RenderObject;
use super::RenderScene;
use crate::draw::map_slots::material_maps;
use crate::gpu::material_cache::ParamOwner;
use crate::passes::shadows::UnbakedCasters;
use crate::Renderer;
use rusty_scene::lighting::probe::change::FieldChange;
use rusty_scene::lighting::probe::ProbeField;
use rusty_scene::view_mode::ViewMode;
use rusty_scene::{Scene, SceneId};

impl Renderer {
    pub(crate) fn extract_scene(&mut self, scene: &Scene) {
        let start = std::time::Instant::now();
        let mut retained = self.retained.take(scene.id());
        let last = self.update_objects(scene, &mut retained);
        self.free_deleted_meshes(scene, &mut retained);
        self.keep_scene(scene.id(), retained);
        self.frame_counters.render_extracted += last.extracted;
        self.frame_counters.render_posed += last.posed;
        self.frame_counters.render_extract_us += start.elapsed().as_micros() as u64;
    }

    /// What is retained of the `ids` that left the World, taken out with its object slots
    /// still held. A skinned one is left to the extract: its bones went with its entity.
    pub(crate) fn take_departed(&mut self, scene: &Scene, ids: &[u32]) -> Vec<(u32, RenderObject)> {
        if self.retained.scene(scene.id()).is_none() {
            return Vec::new();
        }
        let mut retained = self.retained.take(scene.id());
        let departed = retained.take_departed(scene, ids);
        self.keep_scene(scene.id(), retained);
        departed
    }

    fn free_deleted_meshes(&mut self, scene: &Scene, rs: &mut RenderScene) {
        if scene.meshes.keys().eq(rs.library_meshes.iter()) {
            return;
        }
        for name in &rs.library_meshes {
            if !scene.meshes.contains_key(name) {
                let kind = rusty_components::mesh::SCENE_KIND;
                let id = crate::MeshId(format!("{kind}|{name}"));
                self.gpu_meshes.remove(&id);
                self.retained.residency.refused.remove(&id);
            }
        }
        rs.library_meshes = scene.meshes.keys().cloned().collect();
    }

    fn renderer_inputs(&self) -> RendererInputs {
        RendererInputs {
            revision: self.retained.inputs,
            lightmaps_layout: self.lightmaps.layout(),
            static_only: self.capture.static_only,
            density_view: self.density_view,
        }
    }

    fn update_objects(&mut self, scene: &Scene, rs: &mut RenderScene) -> ExtractStats {
        // Read once a frame: any camera in `LightmapDensity` (free camera included)
        // packs densities.
        self.density_view = scene.any_view_mode(ViewMode::LIGHTMAP_DENSITY);
        let now = self.renderer_inputs();
        let (dirty, library) = match &mut rs.inputs {
            Some(inputs) => inputs.read(scene, now),
            None => {
                rs.inputs = Some(Inputs::open(scene, now));
                (Dirty::Rebuild, LibraryEdits::default())
            }
        };
        let rekeyed = self.apply_library(scene, rs, &library);
        let between_ticks = self.draw_poses.repose(scene);
        let change = rs.inputs.as_mut().and_then(|i| i.probe_change.take());
        let stats = match dirty {
            Dirty::Rebuild => self.rebuild_objects(scene, rs),
            Dirty::Some {
                mut whole,
                mut posed,
            } => {
                whole.extend(rekeyed);
                posed.extend(between_ticks);
                posed.extend(rs.shifted_anew(scene, &self.retained.objects));
                let relit = change.map(|c| self.relight(scene, rs, &c, (&whole, &posed)));
                let stats = self.update_some(scene, rs, whole, posed);
                ExtractStats {
                    posed: stats.posed + relit.unwrap_or_default(),
                    ..stats
                }
            }
        };
        let inputs = rs.inputs.as_mut().expect("opened above");
        inputs.uploads_seen = self.retained.meshes.uploads();
        inputs.render_textures_seen = self.retained.render_textures;
        let lod = inputs.take_lod();
        if inputs.regroup {
            rs.regroup(scene, UnbakedCasters::of(scene));
        }
        rs.lod_groups.follow(scene, lod);
        rs.refold_casting();
        rs.occlusion.refresh(scene);
        rs.refresh_casters(scene);
        rs.statics.refresh(&rs.objects);
        if (rs.ray_meshes).refresh(&scene.meshes, &self.retained.meshes) {
            rs.rays.touch();
            rs.rays.touch_moving();
        }
        rs.refresh_plants(scene, &self.retained.nursery);
        stats
    }

    fn apply_library(
        &mut self,
        scene: &Scene,
        rs: &mut RenderScene,
        edits: &LibraryEdits,
    ) -> BTreeSet<u32> {
        let mut rederive: BTreeSet<u32> = rs.users_of(&edits.rekeyed).collect();
        for name in &edits.rekeyed {
            if !scene.materials.contains_key(name) {
                self.retained.records.release_name(scene.id(), name);
            }
        }
        for (name, &params) in &edits.rewritten {
            let Some(asset) = scene.materials.get(name) else {
                continue;
            };
            for (variant, slot) in self.retained.records.variants_of(scene.id(), name) {
                let record = self.variant_record(variant, Some(asset));
                self.retained.records.write(slot, record);
            }
            rs.recast_users(name);
            if !params {
                continue;
            }
            let shader = asset.shader.as_deref();
            let layout = shader.and_then(|s| self.surface_shaders.built_params(s));
            let leans = layout.is_some_and(|l| l.lean(&asset.shader_params).is_some());
            rederive.extend(rs.users_of_name(name).filter(|&id| {
                let leant = || self.lean(scene, id) != rs.objects[&id].lean;
                scene.shader_overrides.of(id).is_some() || (leans && leant())
            }));
            let owner = ParamOwner::Material(scene.id(), name.clone());
            // Only a param buffer something draws is rewritten: `pipeline_id` would compile a
            // shader mid-extract.
            if !self.materials.holds_params(&owner) {
                continue;
            }
            let pipeline = self.surface_shaders.pipeline_id(&self.device, shader);
            if let Some(layout) = self.surface_shaders.params(pipeline) {
                let values = layout.pack_drawn(&asset.shader_params, asset.is_transparent());
                let (device, queue) = (&self.device, &self.queue);
                self.materials.write_params(device, queue, &owner, values);
            }
        }
        rederive
    }

    /// Re-samples the probe SH of the objects a probe change reaches, and no other; one the
    /// frame re-derives or re-poses anyway is left to that.
    fn relight(
        &mut self,
        scene: &Scene,
        rs: &mut RenderScene,
        change: &FieldChange,
        (whole, posed): (&BTreeSet<u32>, &BTreeSet<u32>),
    ) -> u32 {
        let sets = scene.probe_sets();
        let field = ProbeField::new(&sets).shifted(scene.loaded.origin.offset_f32());
        let reached = |o: &RenderObject| change.reaches(&field, o.centre(o.bounds), 0.0);
        let objects = rs.objects.iter_mut();
        let kept = objects.filter(|(id, _)| !whole.contains(id) && !posed.contains(id));
        let mut relit = 0;
        for (&id, object) in kept.filter(|(_, o)| reached(o)) {
            self.pose_object(scene, id, object);
            relit += 1;
        }
        relit
    }

    pub(super) fn rebuild_objects(&mut self, scene: &Scene, rs: &mut RenderScene) -> ExtractStats {
        let ids = scene.world.ids_with_mesh();
        self.upload_meshes_of(scene, &ids);
        self.load_maps_of(scene, &ids);
        let meshed: BTreeSet<u32> = ids.iter().copied().collect();
        let gone: Vec<u32> = rs
            .objects
            .keys()
            .filter(|id| !meshed.contains(id))
            .copied()
            .collect();
        for id in gone {
            let slot = rs.objects[&id].slot;
            self.retained.objects.release(slot);
            rs.set(id, None);
        }
        rs.casting = None;
        rs.occlusion.forget();
        ExtractStats {
            extracted: self.derive_objects(scene, rs, &ids),
            posed: 0,
        }
    }

    fn update_some(
        &mut self,
        scene: &Scene,
        rs: &mut RenderScene,
        mut whole: BTreeSet<u32>,
        posed: BTreeSet<u32>,
    ) -> ExtractStats {
        let changed: Vec<u32> = whole.iter().copied().collect();
        self.upload_meshes_of(scene, &changed);
        let seen = rs.inputs.as_ref().map_or(0, |i| i.uploads_seen);
        if self.retained.meshes.uploads() > seen {
            let meshes = &self.retained.meshes;
            let reshaped = rs.objects.iter();
            let reshaped = reshaped.filter(|(_, o)| meshes.uploaded_since(o.mesh, seen));
            whole.extend(reshaped.map(|(&id, _)| id));
        }
        if rs
            .inputs
            .as_ref()
            .is_some_and(|i| i.render_textures_seen != self.retained.render_textures)
        {
            let reads = rs.objects.iter().filter(|(_, o)| o.reads_render_texture);
            whole.extend(reads.map(|(&id, _)| id));
        }
        let whole: Vec<u32> = whole.into_iter().collect();
        self.load_maps_of(scene, &whole);
        let extracted = self.derive_objects(scene, rs, &whole);
        let mut moved = 0;
        for id in posed
            .into_iter()
            .filter(|id| whole.binary_search(id).is_err())
        {
            if let Some(object) = rs.objects.get_mut(&id) {
                self.pose_object(scene, id, object);
                moved += 1;
                if object.is_static {
                    rs.occlusion.touch(id);
                    rs.casters.touch(id);
                    rs.statics.touch(id, object.slot);
                    rs.rays.touch();
                } else {
                    rs.rays.touch_moving();
                }
            }
        }
        ExtractStats {
            extracted,
            posed: moved,
        }
    }

    fn derive_objects(&mut self, scene: &Scene, rs: &mut RenderScene, ids: &[u32]) -> u32 {
        let mut derived = 0;
        for &id in ids {
            let slot = rs.objects.get(&id).map(|o| o.slot);
            let object = self.extract_object(scene, id, slot);
            match (&object, slot) {
                (None, Some(slot)) => self.retained.objects.release(slot),
                _ => derived += u32::from(object.is_some()),
            }
            rs.set(id, object);
        }
        derived
    }

    /// Loads inactive entities' maps too: re-enabling one must not stall on uploads and mips.
    fn load_maps_of(&mut self, scene: &Scene, entities: &[u32]) {
        for &id in entities {
            let maps = scene
                .material_assets_of(id)
                .flat_map(|m| material_maps(Some(m)));
            for (path, kind) in maps {
                self.load_texture_as(&path, kind);
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct ExtractStats {
    pub extracted: u32,
    pub posed: u32,
}

impl Renderer {
    pub(super) fn keep_scene(&mut self, id: SceneId, rs: RenderScene) {
        if let Some(gone) = self.retained.put(id, rs) {
            self.materials.release_scene(gone);
            self.retained.residency.forget(gone);
            self.stand_ins.forget_scene(gone);
        }
    }
}
