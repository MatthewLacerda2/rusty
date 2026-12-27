use super::headless_or_skip;
use crate::Renderer;
use rusty_core::settings::quality::GpuOcclusionCulling;

pub fn culling_or_skip(width: u32, height: u32) -> Option<Renderer> {
    let mut r = floored_or_skip(width, height)?;
    r.hiz.min_instances = 0;
    Some(r)
}

pub fn on_or_off(on: bool) -> GpuOcclusionCulling {
    match on {
        true => GpuOcclusionCulling::On,
        false => GpuOcclusionCulling::Off,
    }
}

pub fn floored_or_skip(width: u32, height: u32) -> Option<Renderer> {
    let mut r = headless_or_skip(width, height)?;
    r.quality.gpu_occlusion_culling = GpuOcclusionCulling::On;
    r.quality.gpu_cluster_culling = true;
    Some(r)
}
