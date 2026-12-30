//! A ray pass's pipelines and groups, its hits lit by the scene alone or, where the surface
//! cache runs, by its patches and lamps too (`surface_cache/reflect.wgsl`).

use super::super::SsrPasses;
use super::transparent::TransparentRays;
use super::RayTargets;
use crate::gpu::bind_entry as entry;
use crate::gpu::kept::Kept;
use crate::gpu::layout_entries::{storage_entry, texture_entry, uniform_entry};
use crate::gpu::ops::CountedDevice as _;
use crate::gpu::pipelines::LazyPipeline;
use crate::postfx::effects::surface_cache::HitLight;
use crate::postfx::PostFx;
use crate::rays::hardware::RayPipeline;
use crate::rays::{shade::SHADE, Taken};
use rusty_shadergen::compose::CACHE_LIT;

const INPUTS: u32 = 0;
/// The pass's own textures, then the cache's light.
const OWN: u32 = 1;
/// [`HitLight`]'s first binding.
const LIGHT: u32 = 2;

pub(super) struct RayPass {
    plain: RayPipeline,
    cached: RayPipeline,
    beside: wgpu::BindGroupLayout,
}

/// A view's groups while the cache lights its hits.
#[derive(Default)]
pub(super) struct CachedGroups {
    pub(super) opaque: CachedGroup,
    pub(super) transparent: CachedGroup,
}

/// By the pass's textures and the cache's buffers.
#[derive(Default)]
pub(super) struct CachedGroup(Kept<(Vec<wgpu::TextureView>, HitLight), wgpu::BindGroup>);

impl CachedGroup {
    #[cfg(test)]
    pub(super) fn is_held(&self) -> bool {
        self.0.key().is_some()
    }

    pub(super) fn group(
        &mut self,
        (device, pass, textures): (&wgpu::Device, &RayPass, &[&wgpu::TextureView]),
        light: HitLight,
    ) -> wgpu::BindGroup {
        let key: (Vec<_>, _) = (textures.iter().map(|&t| t.clone()).collect(), light);
        let made = self.0.get(key.clone(), || {
            let views = (0..).zip(&key.0);
            let views = views.map(|(b, v)| entry(b, wgpu::BindingResource::TextureView(v)));
            let buffers = (LIGHT..).zip(&key.1);
            let buffers = buffers.map(|(b, buffer)| entry(b, buffer.as_entire_binding()));
            device.counted_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("SSR Rays Cached"),
                layout: &pass.beside,
                entries: &views.chain(buffers).collect::<Vec<_>>(),
            })
        });
        made.clone()
    }
}

impl RayPass {
    /// `own`: the layout of its group of `textures`; `shader`: as `hardware::load` made it.
    pub(super) fn new(
        device: &wgpu::Device,
        (file, shader): (&'static str, &wgpu::ShaderModule),
        [inputs, own, shade]: [&wgpu::BindGroupLayout; 3],
        textures: u32,
    ) -> Self {
        let own_textures = (0..textures).map(|b| texture_entry(b, wgpu::TextureViewDimension::D2));
        let stage = wgpu::ShaderStages::FRAGMENT;
        let light = (LIGHT..LIGHT + 4).map(|b| storage_entry(b, stage));
        let uniform = [uniform_entry(LIGHT + 4, stage)];
        let entries: Vec<_> = own_textures.chain(light).chain(uniform).collect();
        let beside = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("SSR Rays Cached Layout"),
            entries: &entries,
        });
        Self {
            plain: RayPipeline::new(device, (file, shader), [inputs, own, shade]),
            cached: RayPipeline::defined(device, (file, &[CACHE_LIT]), [inputs, &beside, shade]),
            beside,
        }
    }

    pub(super) fn lazy_pipelines(&self) -> [&LazyPipeline; 2] {
        [self.plain.warmed(), self.cached.warmed()]
    }

    /// `cached`: [`CachedGroup::group`]'s, in `own`'s place.
    pub(super) fn draw(
        &self,
        pass: &mut wgpu::RenderPass,
        [inputs, own, shade]: [&wgpu::BindGroup; 3],
        cached: Option<&wgpu::BindGroup>,
        tree: &Taken,
    ) {
        let rays = match cached {
            Some(_) => &self.cached,
            None => &self.plain,
        };
        pass.set_pipeline(rays.get(tree.path));
        pass.set_bind_group(INPUTS, inputs, &[]);
        pass.set_bind_group(OWN, cached.unwrap_or(own), &[]);
        pass.set_bind_group(SHADE, shade, &[]);
        pass.set_bind_group(crate::rays::GROUP, &tree.group, &[]);
        pass.draw(0..3, 0..1);
    }
}

impl PostFx {
    /// *Mixed*'s targets at this size and `divisor`; a clone sharing them.
    pub(in super::super) fn fit_rays(
        &mut self,
        device: &wgpu::Device,
        passes: &SsrPasses,
        (divisor, light): (u32, Option<HitLight>),
    ) -> RayTargets {
        let size = self.full_size;
        let layouts = (&passes.rays, &passes.traced);
        let t = (self.targets).get_or(|| RayTargets::new(device, layouts, size, divisor));
        if !t.fits(size, divisor) {
            *t = RayTargets::new(device, layouts, size, divisor);
        }
        let mut t = t.clone();
        let own = t.march.each_ref().map(|m| &**m);
        t.cached = self.cached_group((device, &passes.rays.ray, &own), light, |g| &mut g.opaque);
        t
    }

    pub(super) fn cached_group(
        &mut self,
        own: (&wgpu::Device, &RayPass, &[&wgpu::TextureView]),
        light: Option<HitLight>,
        which: fn(&mut CachedGroups) -> &mut CachedGroup,
    ) -> Option<wgpu::BindGroup> {
        let Some(light) = light else {
            self.targets.remove::<CachedGroups>();
            return None;
        };
        let groups = self.targets.get_or(CachedGroups::default);
        Some(which(groups).group(own, light))
    }

    /// A kept group holds the texture it reads.
    pub(super) fn remove_transparent_rays(&mut self) {
        self.targets.remove::<TransparentRays>();
        if let Some(groups) = self.targets.get_mut::<CachedGroups>() {
            groups.transparent = CachedGroup::default();
        }
    }

    pub(in super::super) fn remove_rays(&mut self) {
        self.targets.remove::<RayTargets>();
        self.targets.remove::<CachedGroups>();
    }
}
