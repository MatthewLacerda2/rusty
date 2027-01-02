use super::{ssil, ssr, surface_cache, taa, volumetric_fog, ChainPasses};
use crate::gpu::pipelines::{LazyCompute, LazyPipeline};
use crate::gpu::shaders::ShaderRegistry;
use crate::rays::shade::ShadePasses;

pub(crate) struct Passes {
    /// What every effect that traces rays shades their hits with.
    pub ray_shade: ShadePasses,
    /// The chain's: the self-contained effects', and TAA's among those from above.
    pub chain: ChainPasses,
    // sorted: one field per effect the renderer draws itself
    pub ssil: ssil::SsilPasses,
    pub ssr: ssr::SsrPasses,
    pub surface_cache: surface_cache::SurfaceCachePasses,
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
        let mut chain = ChainPasses::new(device, registry);
        (chain.above).get_or(|| taa::TaaPasses::new(device, registry, output_formats));
        Self {
            chain,
            ssil: ssil::SsilPasses::new(device, registry),
            ssr: ssr::SsrPasses::new(device, registry, shade),
            surface_cache: surface_cache::SurfaceCachePasses::new(device, registry, shade),
            volumetric_fog: volumetric_fog::VolumetricFogPasses::new(device, registry),
            ray_shade,
        }
    }

    pub(crate) fn lazy_pipelines(&self) -> Vec<&LazyPipeline> {
        let mut all: Vec<_> = self.ray_shade.lazy_pipelines().iter().collect();
        all.extend(self.chain.lazy_pipelines());
        all.extend(taa::TaaPasses::of(&self.chain).lazy_pipelines());
        all.extend(self.ssil.lazy_pipelines());
        all.extend(self.ssr.lazy_pipelines());
        all.extend(self.surface_cache.lazy_pipelines());
        all
    }

    pub(crate) fn lazy_computes(&self) -> Vec<&LazyCompute> {
        let mut all = self.volumetric_fog.lazy_computes().to_vec();
        all.extend(self.surface_cache.lazy_computes());
        all
    }
}
