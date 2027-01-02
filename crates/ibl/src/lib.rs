//! Image-based lighting: the reflection probes' cubes (baked, loaded and realtime) and the sky's,
//! prefiltered and kept in the textures the scene is shaded from. It knows nothing of
//! `rusty-render`, which renders the faces and hands them over.

#![allow(
    clippy::disallowed_types,
    reason = "platform layer: a hash map's order reaches no tick of the sim"
)]

pub mod capture;
pub mod cube_sample;
pub mod cubemap;
pub mod faces;
pub mod ktx2_encode;
pub mod probe;
pub mod realtime;
pub mod reflection_bake;
pub mod reflection_prefilter;
pub mod reflection_probes;
pub mod sky_cube;
pub mod skybox;
#[doc(hidden)]
pub mod taps;
pub mod upload;

#[cfg(test)]
mod fixture;

use std::sync::OnceLock;

use reflection_prefilter::gpu::ProbePrefilter;
use rusty_gpu::ops::Writes;
use rusty_gpu::timing::GpuTimer;

/// What the probes' passes are recorded with.
#[derive(Clone, Copy)]
pub struct IblGpu<'a> {
    pub device: &'a wgpu::Device,
    pub writes: Writes<'a>,
    pub timer: &'a GpuTimer,
    /// Built by the first cube filtered.
    pub prefilter: &'a OnceLock<ProbePrefilter>,
}

impl<'a> IblGpu<'a> {
    pub fn prefilter(&self) -> &'a ProbePrefilter {
        (self.prefilter).get_or_init(|| ProbePrefilter::new(self.device))
    }
}
