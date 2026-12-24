use super::super::record::{begin, opaque_target, pipeline_layout};
use super::targets::RayTargets;
use crate::gpu::fullscreen::Fullscreen;
use crate::gpu::layout_entries::texture_entry;
use crate::gpu::pipelines::LazyPipeline;
use crate::gpu::shaders::ShaderRegistry;
use crate::postfx::HDR_FORMAT;
use crate::rays::hardware::{self, RayPipeline};
use crate::rays::shade::SHADE;
use crate::rays::Taken;
use crate::timing::{GpuPass, GpuTimer};

const INPUTS: u32 = 0;
const MARCH: u32 = 1;
/// The merge's own group, in the rays' shading group's place.
const MERGED: u32 = 2;

/// `postfx/ssr_rays.wgsl`'s pipelines and its two groups of its own.
pub(crate) struct RayPasses {
    pub(super) merged: wgpu::BindGroupLayout,
    ray: RayPipeline,
    merge: LazyPipeline,
    pub(super) transparent: super::transparent::TransparentRayPass,
}

/// The ray texel's radiance (rgb) and distance (a): `ssr_rays.wgsl`'s `t_rays`.
pub(crate) const RAY_FORMAT: wgpu::TextureFormat = HDR_FORMAT;

impl RayPasses {
    /// `inputs` and `march` are SSR's group 0 and its hits' layout, `shade` `rays::shade`'s.
    pub(crate) fn new(
        device: &wgpu::Device,
        registry: &mut ShaderRegistry,
        [inputs, march, shade]: [&wgpu::BindGroupLayout; 3],
    ) -> Self {
        let file = "postfx/ssr_rays.wgsl";
        let shader = hardware::load(device, registry, file);
        let transparent =
            super::transparent::TransparentRayPass::new(device, registry, (inputs, shade));
        let merged = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("SSR Rays Merge Layout"),
            entries: &[texture_entry(9, wgpu::TextureViewDimension::D2)],
        });
        let merge_layout = pipeline_layout(device, &[inputs, march, &merged]);
        let ray = RayPipeline::new(device, (file, &shader), [inputs, march, shade]);
        let merge = LazyPipeline::new(device, move |device| {
            let targets = [HDR_FORMAT; 2].map(|f| Some(opaque_target(f)));
            Fullscreen {
                label: "SSR Rays Merge Pipeline",
                shader: &shader,
                layout: &merge_layout,
                vs: "vs_fullscreen",
                fs: "fs_merge",
            }
            .colour(device, &targets)
        });
        Self {
            merged,
            ray,
            merge,
            transparent,
        }
    }

    pub(crate) fn lazy_pipelines(&self) -> [&LazyPipeline; 4] {
        let [rays, bound] = self.transparent.lazy_pipelines();
        [self.ray.warmed(), &self.merge, rays, bound]
    }
}

/// What a frame's rays bind beside SSR's own group: the shading inputs and the tree.
pub(crate) struct RayGroups<'a> {
    pub inputs: &'a wgpu::BindGroup,
    pub shade: &'a wgpu::BindGroup,
    pub tree: &'a Taken,
}

/// Traces the march's misses into the rays' target, then merges them with the march's hits
/// (`t`'s) into `tops`, the pyramids' first level.
pub(crate) fn trace_and_merge(
    encoder: &mut wgpu::CommandEncoder,
    passes: &RayPasses,
    groups: RayGroups,
    (t, tops): (&RayTargets, [&wgpu::TextureView; 2]),
    timer: &GpuTimer,
) {
    let clear = wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT);
    // One pair over both passes: `ssr_rays` is the trace, the shading and the merge.
    let (open, close) = timer.render_span(GpuPass::SsrRays);
    {
        let mut pass = begin(encoder, "SSR Rays", &[(&t.rays, clear)], open);
        pass.set_pipeline(passes.ray.get(groups.tree.path));
        pass.set_bind_group(INPUTS, groups.inputs, &[]);
        pass.set_bind_group(MARCH, &t.march_group, &[]);
        pass.set_bind_group(SHADE, groups.shade, &[]);
        pass.set_bind_group(crate::rays::GROUP, &groups.tree.group, &[]);
        pass.draw(0..3, 0..1);
    }
    let targets = tops.map(|v| (v, clear));
    let mut pass = begin(encoder, "SSR Rays Merge", &targets, close);
    pass.set_pipeline(passes.merge.get());
    pass.set_bind_group(INPUTS, groups.inputs, &[]);
    pass.set_bind_group(MARCH, &t.march_group, &[]);
    pass.set_bind_group(MERGED, &t.merge_group, &[]);
    pass.draw(0..3, 0..1);
}
