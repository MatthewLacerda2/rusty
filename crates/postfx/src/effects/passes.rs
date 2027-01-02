use super::{bloom, depth_of_field, exposure, lens_flare, motion_blur, Slots};
use rusty_gpu::pipelines::LazyPipeline;
use rusty_gpu::shaders::ShaderRegistry;

/// The effects' pipelines.
pub struct ChainPasses {
    /// Those of an effect drawn from a crate above, put there by it.
    pub above: Slots,
    // sorted: one field per effect with a pass of its own
    pub bloom: bloom::BloomPasses,
    pub depth_of_field: depth_of_field::DofPasses,
    pub exposure: exposure::ExposurePasses,
    pub lens_flare: lens_flare::FlarePasses,
    pub motion_blur: motion_blur::MotionBlurPasses,
}

impl ChainPasses {
    pub fn new(device: &wgpu::Device, registry: &mut ShaderRegistry) -> Self {
        Self {
            bloom: bloom::BloomPasses::new(device, registry),
            depth_of_field: depth_of_field::DofPasses::new(device, registry),
            exposure: exposure::ExposurePasses::new(device, registry),
            lens_flare: lens_flare::FlarePasses::new(device, registry),
            motion_blur: motion_blur::MotionBlurPasses::new(device, registry),
            above: Slots::default(),
        }
    }

    /// Without those in `above`.
    pub fn lazy_pipelines(&self) -> Vec<&LazyPipeline> {
        let mut all = self.bloom.lazy_pipelines().to_vec();
        all.extend(self.depth_of_field.lazy_pipelines());
        all.extend(self.lens_flare.lazy_pipelines());
        all.extend(self.motion_blur.lazy_pipelines());
        all
    }
}
