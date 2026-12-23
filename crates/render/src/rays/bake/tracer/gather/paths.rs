//! What crosses to `rt/bake_gather.wgsl`: its parameters, a texel's paths, and how many texels
//! one chunk sends.

use glam::Vec3;

use super::super::packing::{halves, Texel, CHUNK_RAYS, MAX_CHUNK, MIN_CHUNK};
use rusty_scene::lighting::settings::BakeSettings;

/// `rt/bake_gather.wgsl`'s `GatherParams`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub(in super::super) struct GatherParams {
    pub seed: [u32; 2],
    pub bounces: u32,
    pub count: u32,
}

impl GatherParams {
    pub fn of(settings: &BakeSettings) -> Self {
        Self {
            seed: halves(settings.seed),
            bounces: settings.bounces,
            count: 0,
        }
    }
}

/// One texel's paths: `rt/bake_gather.wgsl`'s `PathTexel`. `paths` is this pass's share; its
/// stream (once not `fresh`) and sums stay with the tracer between passes.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct PathTexel {
    pub position: [f32; 3],
    pub mesh: u32,
    pub normal: [f32; 3],
    pub index: u32,
    pub sum: [f32; 3],
    pub paths: u32,
    pub dir: [f32; 3],
    pub fresh: u32,
    pub rng: [u32; 2],
    pub pad: [u32; 2],
}

impl PathTexel {
    pub fn of(texel: &Texel) -> Self {
        Self {
            position: texel.position,
            mesh: texel.mesh,
            normal: texel.normal,
            index: texel.index,
            fresh: 1,
            ..Default::default()
        }
    }

    /// Its indirect light and direction after `n` paths.
    pub fn mean(&self, n: u32) -> (Vec3, Vec3) {
        let n = n.max(1) as f32;
        (
            Vec3::from_array(self.sum) / n,
            Vec3::from_array(self.dir) / n,
        )
    }
}

/// Rays one path casts at most: its own next event's shadow ray, then a bounce ray and a
/// shadow ray per bounce.
pub(in super::super) fn path_rays(bounces: u32) -> u64 {
    1 + 2 * u64::from(bounces.max(1))
}

/// Texels the first gather chunk holds, each tracing `paths` paths:
/// [`CHUNK_RAYS`] over its rays.
pub(in super::super) fn gather_chunk(paths: u32, bounces: u32) -> usize {
    let per = u64::from(paths.max(1)) * path_rays(bounces);
    ((CHUNK_RAYS / per) as usize).clamp(MIN_CHUNK, MAX_CHUNK)
}

/// The chunk a bake at `settings` starts its passes with.
pub(in super::super) fn settings_chunk(settings: &BakeSettings) -> usize {
    let per_pass = settings.samples_per_pass.clamp(1, settings.samples.max(1));
    gather_chunk(per_pass, settings.bounces)
}
