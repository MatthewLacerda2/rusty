//! What crosses to `rt/bake_direct.wgsl`: its parameters, a texel, its light, and how many
//! texels one chunk sends.

use glam::{Vec3, Vec4};

use super::lamps::Lamp;
use rusty_lighting::lightmap::{stream_seeds, BakeScene, TexelLight};
use rusty_scene::lighting::settings::BakeSettings;
use rusty_scene::lighting::DiffuseModel;

/// Both shaders' `@workgroup_size`.
pub(super) const WORKGROUP: u32 = 64;
/// `trace::validity::PROBES`: each texel's validity rays.
const VALIDITY_RAYS: u64 = 32;
/// Rays one submission traces at most, by [`chunk`]'s bound per texel: at 10⁸ rays a second, tens
/// of milliseconds, far under a driver's watchdog (Windows': 2 s) on any level.
pub(super) const CHUNK_RAYS: u64 = 1 << 22;
/// Texels a chunk holds: at most 64 Ki (5 MiB of paths each way), at least a workgroup.
pub(super) const MAX_CHUNK: usize = 1 << 16;
pub(super) const MIN_CHUNK: usize = WORKGROUP as usize;
/// `DirectParams::flags`.
const HALF_LAMBERT: u32 = 1;
const AREA_PROBE: u32 = 2;

/// `rt/bake_direct.wgsl`'s `DirectParams`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct Params {
    pub probes_seed: [u32; 2],
    pub direct_seed: [u32; 2],
    pub lamps: u32,
    pub strata: u32,
    pub tolerance: f32,
    pub flags: u32,
    pub count: u32,
    pub pad: [u32; 3],
}

/// One texel to trace: `mesh` and `index` seed its streams.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct Texel {
    pub position: [f32; 3],
    pub mesh: u32,
    pub normal: [f32; 3],
    pub index: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct Lit {
    direct: [f32; 3],
    valid: u32,
    dir: [f32; 3],
    pad: u32,
    mask: [f32; 4],
}

impl Lit {
    pub fn light(&self) -> TexelLight {
        if self.valid == 0 {
            return TexelLight::INSIDE;
        }
        TexelLight {
            direct: Vec3::from_array(self.direct),
            direct_dir: Vec3::from_array(self.dir),
            mask: Vec4::from_array(self.mask),
            valid: true,
            ..TexelLight::INSIDE
        }
    }
}

pub(super) fn halves(seed: u64) -> [u32; 2] {
    [seed as u32, (seed >> 32) as u32]
}

pub(super) fn params(scene: &BakeScene, settings: &BakeSettings) -> Params {
    let seeds = stream_seeds(settings.seed);
    let half = u32::from(scene.diffuse == DiffuseModel::HalfLambert) * HALF_LAMBERT;
    Params {
        probes_seed: halves(seeds.probes),
        direct_seed: halves(seeds.direct),
        lamps: scene.lights.len() as u32,
        strata: (settings.direct_sample_count().max(1) as f32).sqrt().ceil() as u32,
        tolerance: BakeSettings::backface_tolerance_of(settings.backface_tolerance),
        flags: half | AREA_PROBE,
        ..Default::default()
    }
}

/// Texels a chunk holds: [`CHUNK_RAYS`] over the most rays one texel can cast.
pub(super) fn chunk(lamps: &[Lamp], strata: u32) -> usize {
    let per = VALIDITY_RAYS + lamps.iter().map(|l| l.rays(strata)).sum::<u64>();
    ((CHUNK_RAYS / per) as usize).clamp(MIN_CHUNK, MAX_CHUNK)
}
