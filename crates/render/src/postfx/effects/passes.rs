use super::{
    bloom, depth_of_field, exposure, lens_flare, motion_blur, ssil, ssr, surface_cache, taa,
    volumetric_fog,
};
use crate::gpu::pipelines::{LazyCompute, LazyPipeline};
use crate::gpu::shaders::ShaderRegistry;
use crate::rays::shade::ShadePasses;

pub(crate) struct Passes {
    /// What every effect that traces rays shades their hits with.
    pub ray_shade: ShadePasses,
    // sorted: one field per effect with a pass of its own
    pub bloom: bloom::BloomPasses,
    pub depth_of_field: depth_of_field::DofPasses,
    pub exposure: exposure::ExposurePasses,
    pub lens_flare: lens_flare::FlarePasses,
    pub motion_blur: motion_blur::MotionBlurPasses,
    pub ssil: ssil::SsilPasses,
    pub ssr: ssr::SsrPasses,
    pub surface_cache: surface_cache::SurfaceCachePasses,
    pub taa: taa::TaaPasses,
    pub volumetric_fog: volumetric_fog::VolumetricFogPasses,
}

impl Passes {
    pub(crate) fn new(
        device: &wgpu::Device,
        registry: &mut ShaderRegistry,
        output_formats: &[wgpu::TextureFormat],
    ) -> Self {
        let ray_shade = ShadePasses::new(device, registry);
        let shade = &ray_shade.layout;
        Self {
            bloom: bloom::BloomPasses::new(device, registry),
            depth_of_field: depth_of_field::DofPasses::new(device, registry),
            exposure: exposure::ExposurePasses::new(device, registry),
            lens_flare: lens_flare::FlarePasses::new(device, registry),
            motion_blur: motion_blur::MotionBlurPasses::new(device, registry),
            ssil: ssil::SsilPasses::new(device, registry),
            ssr: ssr::SsrPasses::new(device, registry, shade),
            surface_cache: surface_cache::SurfaceCachePasses::new(device, registry, shade),
            taa: taa::TaaPasses::new(device, registry, output_formats),
            volumetric_fog: volumetric_fog::VolumetricFogPasses::new(device, registry),
            ray_shade,
        }
    }

    pub(crate) fn lazy_pipelines(&self) -> Vec<&LazyPipeline> {
        let mut all: Vec<_> = self.ray_shade.lazy_pipelines().iter().collect();
        all.extend(self.bloom.lazy_pipelines());
        all.extend(self.depth_of_field.lazy_pipelines());
        all.extend(self.lens_flare.lazy_pipelines());
        all.extend(self.motion_blur.lazy_pipelines());
        all.extend(self.ssil.lazy_pipelines());
        all.extend(self.ssr.lazy_pipelines());
        all.extend(self.surface_cache.lazy_pipelines());
        all.extend(self.taa.lazy_pipelines());
        all
    }

    pub(crate) fn lazy_computes(&self) -> Vec<&LazyCompute> {
        let mut all = self.volumetric_fog.lazy_computes().to_vec();
        all.extend(self.surface_cache.lazy_computes());
        all
    }
}
