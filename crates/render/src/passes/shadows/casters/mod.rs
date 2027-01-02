mod buffer;
mod cull;
mod gather;
mod grass;
mod reach;
mod runs;
mod statics;
mod sweep;

use std::collections::HashMap;
use std::ops::Range;

use super::clips::Clip;
use super::ShadowRenderer;
use crate::draw::batch::IndexRun;
use crate::gpu::draw_buffers::JointMatrix;
use crate::gpu::groups;
use crate::gpu::material_cache::MaterialCache;
use crate::gpu::pipelines::surface::SurfaceShaders;
use crate::gpu::pipelines::winding::Facing;
use crate::lod::mesh_levels::CastLevels;
use crate::scene::{MaterialRecords, MeshHandle, MeshHandles, RenderScene};
use crate::{GpuMesh, MeshId, SmallObjectCull};
pub(super) use buffer::CasterBuffer;
use buffer::{CasterData, CasterRecords, CasterUpload};
pub(super) use cull::LightVolume;
pub(crate) use cull::ShadowCulls;
use glam::Mat4;
use reach::Reach;
use runs::batch_casters;
pub(crate) use runs::{shadow_runs, ShadowRun};
use rusty_components::RenderFace;
use rusty_scene::Scene;
pub(super) use statics::KeptStatics;
use statics::Picked;
pub(super) use sweep::{Gather, Sweep};

/// Its material's render face, as Unity's ShadowCaster pass culls by `_Cull`.
pub(super) fn caster_facing(world: Mat4, two_sided: bool, face: RenderFace) -> Facing {
    match two_sided {
        true => Facing::Both,
        false => Facing::of(world, face),
    }
}

/// Field order is the derived sort order: facing first, so one clip pipeline's facings don't
/// alternate per material.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct CasterKey {
    pub facing: Facing,
    pub clip: Option<Clip>,
    pub mesh: MeshHandle,
    pub indices: IndexRun,
}

pub(super) struct CasterBatch {
    key: CasterKey,
    instances: Range<u32>,
    record: u32,
}

impl CasterBatch {
    pub(super) fn counts(&self) -> (u32, u32) {
        (self.key.indices.len(), self.instances.len() as u32)
    }

    /// Than the full mesh.
    pub(super) fn coarser(&self, frame: &CasterFrame) -> bool {
        let mesh = frame.gpu_mesh(self.key.mesh);
        mesh.is_some_and(|mesh| self.key.indices.start >= mesh.num_indices)
    }
}

pub(super) struct CasterFrame<'a> {
    pub device: &'a wgpu::Device,
    pub queue: &'a wgpu::Queue,
    pub scene: &'a Scene,
    pub objects: &'a RenderScene,
    pub gpu_meshes: &'a HashMap<MeshId, GpuMesh>,
    pub meshes: &'a MeshHandles,
    pub materials: &'a MaterialCache,
    pub records: &'a MaterialRecords,
    pub surfaces: &'a SurfaceShaders,
    pub statics: super::StaticsKey,
    pub timer: &'a crate::timing::GpuTimer,
    pub small: SmallObjectCull,
    pub levels: CastLevels<'a>,
    pub grass: &'a [crate::grass::GrassCaster],
    pub clumps: &'a wgpu::Buffer,
    /// Every skinned mesh's rows (`gpu::mesh::skins`).
    pub skins: &'a wgpu::Buffer,
}

impl CasterFrame<'_> {
    fn gpu_mesh(&self, handle: MeshHandle) -> Option<&GpuMesh> {
        self.gpu_meshes.get(self.meshes.id(handle))
    }
}

impl ShadowRenderer {
    pub(super) fn prepare_casters(
        &mut self,
        frame: &CasterFrame,
        gather: Gather,
        volumes: &[LightVolume],
    ) -> Vec<Vec<CasterBatch>> {
        frame.timer.lap("shadows");
        let start = std::time::Instant::now();
        let (mut per_volume, matrices, joints) = self.batch_volumes(frame, gather, volumes);
        let clips = per_volume.iter().flatten().map(|b| b.key.clip.as_ref());
        let records = CasterRecords::new(clips, frame.records.table());
        for batch in per_volume.iter_mut().flatten() {
            batch.record = records.index(batch.key.clip.as_ref());
        }
        self.culls.gather_us += start.elapsed().as_micros() as u64;
        frame.timer.lap("shadow_gather");
        let buffer = match gather.sweep {
            Sweep::Static => &mut self.static_casters,
            Sweep::Dynamic => &mut self.dynamic_casters,
            Sweep::AtlasStatic => &mut self.atlas.static_casters,
            Sweep::AtlasDynamic => &mut self.atlas.dynamic_casters,
        };
        let layout = &self.entity_layout;
        let sweep = CasterUpload {
            casters: &matrices,
            joints: &joints,
            records: &records,
            draws: &records.draws(),
            clumps: None,
            skins: frame.skins,
        };
        buffer.upload(frame.device, frame.queue, layout, sweep);
        per_volume
    }

    /// Each volume's draws, and the instances and joints they index.
    fn batch_volumes(
        &mut self,
        frame: &CasterFrame,
        gather: Gather,
        volumes: &[LightVolume],
    ) -> (Vec<Vec<CasterBatch>>, Vec<CasterData>, Vec<JointMatrix>) {
        let views: Vec<Mat4> = volumes.iter().map(|v| v.view_proj).collect();
        let keeps = self.index_casters && gather.sweep.baked();
        let mut statics = std::mem::take(self.statics_of(gather.sweep));
        let kept = match keeps {
            true => statics.pick(frame, &gather, &views),
            false => Picked::default(),
        };
        let (candidates, joints) = match self.index_casters {
            true => {
                // What a static sweep keeps is picked: it gathers the rest.
                let views = if keeps { &[][..] } else { &views };
                // A static sweep draws the baked of a level the camera may hide.
                let hides = |id| !keeps && gather.lod.hides(id);
                let near = frame.objects.casters_near(views, gather.near(), hides);
                self.collect_casters(frame, &gather, near)
            }
            false => self.collect_casters(frame, &gather, frame.objects.objects()),
        };
        let (walls, pvs) = (frame.objects.walls(), &frame.objects.occlusion);
        let index = self.index_casters.then(|| frame.objects.caster_index());
        let reach = Reach::new(&candidates, index);
        let mut matrices = Vec::new();
        let mut per_volume = Vec::with_capacity(volumes.len());
        for (i, volume) in volumes.iter().enumerate() {
            let volume = volume.clone().resident(walls);
            let picked = reach.of(volume.view_proj);
            let picked = picked.into_iter().flat_map(|runs| &candidates[runs]);
            let picked = statics.of(&kept, i).chain(picked);
            let casters = cull::cull(picked, volume, pvs, &mut self.culls);
            let batches = batch_casters(casters, self.instancing, &mut matrices);
            self.drawn.extend(batches.iter().map(CasterBatch::counts));
            per_volume.push(batches);
        }
        *self.statics_of(gather.sweep) = statics;
        (per_volume, matrices, joints)
    }

    fn statics_of(&mut self, sweep: Sweep) -> &mut KeptStatics {
        match sweep {
            Sweep::Static | Sweep::Dynamic => &mut self.statics,
            Sweep::AtlasStatic | Sweep::AtlasDynamic => &mut self.atlas.statics,
        }
    }

    pub(super) fn draw_casters<'a>(
        &'a self,
        render_pass: &mut wgpu::RenderPass<'a>,
        frame: &CasterFrame<'a>,
        batches: &[CasterBatch],
        sweep: Sweep,
        volume: usize,
    ) {
        let (casters, global) = match sweep {
            Sweep::Static => (&self.static_casters, &self.global_bind_group),
            Sweep::Dynamic => (&self.dynamic_casters, &self.global_bind_group),
            Sweep::AtlasStatic => (&self.atlas.static_casters, &self.atlas.global),
            Sweep::AtlasDynamic => (&self.atlas.dynamic_casters, &self.atlas.global),
        };
        let offset = (volume as u64 * super::LIGHT_SPACE_STRIDE) as u32;
        render_pass.set_bind_group(groups::GLOBAL, global, &[offset]);
        let (mut bound, mut record) = (None, None);
        for batch in batches {
            let Some(gpu_mesh) = frame.gpu_mesh(batch.key.mesh) else {
                continue;
            };
            let (clip, facing) = (batch.key.clip, batch.key.facing);
            let wanted = (clip.map(|c| c.pipeline), facing);
            if bound != Some(wanted) {
                render_pass.set_pipeline(self.pipeline_for(frame.surfaces, clip, facing));
                bound = Some(wanted);
            }
            if record != Some(batch.record) {
                let offsets = CasterBuffer::offsets(batch.record);
                render_pass.set_bind_group(groups::DRAW, &casters.bind_group, &offsets);
                record = Some(batch.record);
            }
            if let Some(clip) = clip {
                render_pass.set_bind_group(
                    groups::MATERIAL,
                    frame.materials.group(clip.material),
                    &[],
                );
            }
            match clip {
                Some(_) => gpu_mesh.bind(render_pass),
                None => gpu_mesh.bind_positions(render_pass),
            }
            render_pass.draw_indexed(batch.key.indices.range(), 0, batch.instances.clone());
        }
    }
}

#[cfg(test)]
mod cull_tests;
#[cfg(test)]
mod layout_tests;
#[cfg(test)]
mod levels_gpu_tests;
#[cfg(test)]
mod material_tests;
#[cfg(test)]
mod reach_tests;
#[cfg(test)]
mod rest_gpu_tests;
#[cfg(test)]
mod tests;
