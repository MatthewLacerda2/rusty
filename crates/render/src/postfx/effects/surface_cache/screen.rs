//! The cache on screen, before the opaque pass that reads it: gathered at a part of the scene's
//! resolution (`surface_cache/gather.wgsl`), blurred and brought up to its size
//! (`surface_cache/filter.wgsl`).

use super::passes::{FRAME, OWN};
use crate::gpu::bind_entry as entry;
use crate::gpu::fullscreen::Fullscreen;
use crate::gpu::layout_entries::texture_entry;
use crate::gpu::ops::{CountedDevice as _, CountedEncoder as _};
use crate::gpu::pipelines::LazyPipeline;
use crate::gpu::shaders::ShaderRegistry;
use crate::postfx::{PfxTarget, PostFx, HDR_FORMAT};
use crate::timing::{GpuPass, GpuTimer};

const TWO: [Option<wgpu::ColorTargetState>; 2] = {
    const HDR: Option<wgpu::ColorTargetState> = Some(wgpu::ColorTargetState {
        format: HDR_FORMAT,
        blend: None,
        write_mask: wgpu::ColorWrites::ALL,
    });
    [HDR, HDR]
};

pub(super) struct ScreenPasses {
    filtered: wgpu::BindGroupLayout,
    gather: LazyPipeline,
    blur: LazyPipeline,
    enlarge: LazyPipeline,
}

impl ScreenPasses {
    /// `shown`: the entries and the patches, as a fragment stage reads them.
    pub(super) fn new(
        device: &wgpu::Device,
        registry: &mut ShaderRegistry,
        [frame, shown]: [&wgpu::BindGroupLayout; 2],
    ) -> Self {
        let d2 = wgpu::TextureViewDimension::D2;
        let filtered = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Surface Cache Filter Layout"),
            entries: &[texture_entry(0, d2), texture_entry(1, d2)],
        });
        let gather = registry.load(device, "surface_cache/gather.wgsl", "Surface Cache Gather");
        let filter = registry.load(device, "surface_cache/filter.wgsl", "Surface Cache Filter");
        let pipeline = |label, (shader, own), fs, targets: usize| {
            let layout = layout(device, label, [frame, own]);
            let shader = wgpu::ShaderModule::clone(shader);
            LazyPipeline::new(device, move |device| {
                let pass = Fullscreen {
                    label,
                    shader: &shader,
                    layout: &layout,
                    vs: "vs_fullscreen",
                    fs,
                };
                pass.colour(device, &TWO[..targets])
            })
        };
        let filter = (&filter, &filtered);
        Self {
            gather: pipeline("Surface Cache Gather", (&gather, shown), "fs_gather", 2),
            blur: pipeline("Surface Cache Blur", filter, "fs_blur", 1),
            enlarge: pipeline("Surface Cache Enlarge", filter, "fs_enlarge", 1),
            filtered,
        }
    }

    pub(super) fn lazy_pipelines(&self) -> impl Iterator<Item = &LazyPipeline> {
        [&self.gather, &self.blur, &self.enlarge].into_iter()
    }
}

pub(super) fn layout(
    device: &wgpu::Device,
    label: &str,
    groups: [&wgpu::BindGroupLayout; 2],
) -> wgpu::PipelineLayout {
    device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(label),
        bind_group_layouts: &groups.map(Some),
        immediate_size: 0,
    })
}

pub(super) struct Screen {
    gathered: [PfxTarget; 2],
    blurred: PfxTarget,
    pub(super) full: PfxTarget,
    /// `full`, as the forward pass's slot binds it.
    pub(super) read: wgpu::TextureView,
    blur: wgpu::BindGroup,
    enlarge: wgpu::BindGroup,
}

impl Screen {
    /// `divisor`: pixels along a gathered texel.
    pub(super) fn new(
        device: &wgpu::Device,
        passes: &ScreenPasses,
        (w, h): (u32, u32),
        divisor: u32,
    ) -> Self {
        let make = |label, by: u32| {
            let (w, h) = (w.div_ceil(by), h.div_ceil(by));
            PostFx::target(device, w, h, label, HDR_FORMAT)
        };
        let gathered =
            ["Surface Cache Light", "Surface Cache Surface"].map(|label| make(label, divisor));
        let blurred = make("Surface Cache Blurred", divisor);
        let full = make("Surface Cache Full", 1);
        let read = full.texture.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        let group = |label, light: &PfxTarget| {
            device.counted_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(label),
                layout: &passes.filtered,
                entries: &[
                    entry(0, wgpu::BindingResource::TextureView(&light.view)),
                    entry(1, wgpu::BindingResource::TextureView(&gathered[1].view)),
                ],
            })
        };
        Self {
            blur: group("Surface Cache Blur", &gathered[0]),
            enlarge: group("Surface Cache Enlarge", &blurred),
            gathered,
            blurred,
            full,
            read,
        }
    }

    pub(super) fn bytes(&self) -> u64 {
        let [light, surface] = &self.gathered;
        let texels = |t: &PfxTarget| {
            let size = t.texture.size();
            u64::from(size.width) * u64::from(size.height)
        };
        let all = [light, surface, &self.blurred, &self.full];
        all.map(texels).iter().sum::<u64>() * 8
    }

    /// `frame` and `shown`: `cache.wgsl`'s group, and the entries and the patches.
    pub(super) fn record(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        passes: &ScreenPasses,
        [frame, shown]: [&wgpu::BindGroup; 2],
        timer: &GpuTimer,
    ) {
        let [light, surface] = &self.gathered;
        let mut draw = |pipeline: &LazyPipeline, own, targets: &[&PfxTarget]| {
            let targets: Vec<_> = targets.iter().map(|t| attachment(&t.view)).collect();
            let mut pass = encoder.counted_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Surface Cache Screen"),
                color_attachments: &targets,
                depth_stencil_attachment: None,
                timestamp_writes: timer.writes(GpuPass::SurfaceCacheScreen),
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(pipeline.get());
            pass.set_bind_group(FRAME, frame, &[]);
            pass.set_bind_group(OWN, own, &[]);
            pass.draw(0..3, 0..1);
        };
        draw(&passes.gather, shown, &[light, surface]);
        draw(&passes.blur, &self.blur, &[&self.blurred]);
        draw(&passes.enlarge, &self.enlarge, &[&self.full]);
    }
}

fn attachment(view: &wgpu::TextureView) -> Option<wgpu::RenderPassColorAttachment<'_>> {
    Some(wgpu::RenderPassColorAttachment {
        view,
        depth_slice: None,
        resolve_target: None,
        ops: wgpu::Operations {
            load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
            store: wgpu::StoreOp::Store,
        },
    })
}
