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

const TARGETS: [Option<wgpu::ColorTargetState>; 3] = {
    const HDR: Option<wgpu::ColorTargetState> = Some(wgpu::ColorTargetState {
        format: HDR_FORMAT,
        blend: None,
        write_mask: wgpu::ColorWrites::ALL,
    });
    [HDR, HDR, HDR]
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
            entries: &[0, 1, 2].map(|b| texture_entry(b, d2)),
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
                pass.colour(device, &TARGETS[..targets])
            })
        };
        let filter = (&filter, &filtered);
        Self {
            gather: pipeline("Surface Cache Gather", (&gather, shown), "fs_gather", 3),
            blur: pipeline("Surface Cache Blur", filter, "fs_blur", 2),
            enlarge: pipeline("Surface Cache Enlarge", filter, "fs_enlarge", 2),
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
    /// `gather.wgsl`'s `Gathered`, in order.
    gathered: [PfxTarget; 3],
    /// `filter.wgsl`'s `Filtered`, as `full`'s layers are.
    blurred: [PfxTarget; 2],
    pub(super) full: wgpu::Texture,
    pub(super) layers: [wgpu::TextureView; 2],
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
            PostFx::target(device, w, h, label, HDR_FORMAT).uncounted()
        };
        let gathered = [
            "Surface Cache Light",
            "Surface Cache Surface",
            "Surface Cache Leaning",
        ]
        .map(|label| make(label, divisor));
        let blurred = ["Surface Cache Blurred", "Surface Cache Leaning Blurred"]
            .map(|label| make(label, divisor));
        let full = full(device, (w, h));
        let layers = [0, 1].map(|base_array_layer| {
            full.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::D2),
                base_array_layer,
                array_layer_count: Some(1),
                ..Default::default()
            })
        });
        let read = full.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        let group = |label, light: &PfxTarget, leaning: &PfxTarget| {
            device.counted_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(label),
                layout: &passes.filtered,
                entries: &[
                    entry(0, wgpu::BindingResource::TextureView(&light.view)),
                    entry(1, wgpu::BindingResource::TextureView(&gathered[1].view)),
                    entry(2, wgpu::BindingResource::TextureView(&leaning.view)),
                ],
            })
        };
        Self {
            blur: group("Surface Cache Blur", &gathered[0], &gathered[2]),
            enlarge: group("Surface Cache Enlarge", &blurred[0], &blurred[1]),
            gathered,
            blurred,
            full,
            layers,
            read,
        }
    }

    pub(super) fn bytes(&self) -> u64 {
        let texels = |t: &wgpu::Texture| {
            let size = t.size();
            let layer = u64::from(size.width) * u64::from(size.height);
            layer * u64::from(size.depth_or_array_layers)
        };
        let parts = self.gathered.iter().chain(&self.blurred);
        let parts = parts.map(|t| texels(&t.texture)).sum::<u64>();
        (parts + texels(&self.full)) * 8
    }

    /// `frame` and `shown`: `cache.wgsl`'s group, and the entries and the patches.
    pub(super) fn record(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        passes: &ScreenPasses,
        [frame, shown]: [&wgpu::BindGroup; 2],
        timer: &GpuTimer,
    ) {
        let mut draw = |pipeline: &LazyPipeline, own, targets: &[&wgpu::TextureView]| {
            let targets: Vec<_> = targets.iter().map(|t| attachment(t)).collect();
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
        draw(
            &passes.gather,
            shown,
            &self.gathered.each_ref().map(|t| &t.view),
        );
        draw(
            &passes.blur,
            &self.blur,
            &self.blurred.each_ref().map(|t| &t.view),
        );
        draw(&passes.enlarge, &self.enlarge, &self.layers.each_ref());
    }
}

fn full(device: &wgpu::Device, (width, height): (u32, u32)) -> wgpu::Texture {
    use wgpu::TextureUsages as U;
    device.counted_texture(&wgpu::TextureDescriptor {
        label: Some("Surface Cache Full"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 2,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: HDR_FORMAT,
        usage: U::RENDER_ATTACHMENT | U::TEXTURE_BINDING | U::COPY_SRC,
        view_formats: &[],
    })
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
