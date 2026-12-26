use crate::gpu::bind_entry as entry;
use crate::gpu::fullscreen::Fullscreen;
use crate::gpu::layout_entries::{depth_entry, texture_entry, uniform_entry};
use crate::gpu::ops::{CountedDevice as _, CountedEncoder as _};
use crate::gpu::pipelines::LazyPipeline;
use crate::gpu::shaders::ShaderRegistry;
use crate::postfx::HDR_FORMAT;
use crate::timing::{GpuPass, GpuTimer};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stage {
    Source,
    /// Above one bounce: the source and what each surface passes on.
    SourceAndResponse,
    /// The bounces' sum and, in a target each, the orders the next frame bounces on.
    Gather {
        kept: usize,
    },
    Blur,
    Accumulate,
    Upsample,
    /// Beside the surface cache: the blur over texels gathered alike.
    BlurAlike,
    /// There too: less what a patch there averages.
    Level,
    UpsampleLevel,
}

impl Stage {
    const ALL: [Self; 9 + MAX_KEPT] = [
        Self::Source,
        Self::SourceAndResponse,
        Self::Gather { kept: 0 },
        Self::Gather { kept: 1 },
        Self::Gather { kept: 2 },
        Self::Gather { kept: 3 },
        Self::Gather { kept: 4 },
        Self::Blur,
        Self::Accumulate,
        Self::Upsample,
        Self::BlurAlike,
        Self::Level,
        Self::UpsampleLevel,
    ];

    fn index(self) -> usize {
        let at = Self::ALL.iter().position(|s| *s == self);
        at.expect("every stage has a pipeline")
    }

    fn label(self) -> &'static str {
        match self {
            Self::Source | Self::SourceAndResponse => "SSIL Source Pass",
            Self::Gather { .. } => "SSIL Gather Pass",
            Self::Blur | Self::BlurAlike => "SSIL Blur Pass",
            Self::Accumulate => "SSIL Accumulate Pass",
            Self::Level => "SSIL Level Pass",
            Self::Upsample | Self::UpsampleLevel => "SSIL Upsample Pass",
        }
    }

    fn entry(self) -> &'static str {
        match self {
            Self::Source => "fs_source",
            Self::SourceAndResponse => "fs_source_and_response",
            Self::Gather { kept: 0 } => "fs_gather",
            Self::Gather { .. } => "fs_gather_orders",
            Self::Blur | Self::BlurAlike => "fs_blur",
            Self::Accumulate => "fs_accumulate",
            Self::Level => "fs_level",
            Self::Upsample | Self::UpsampleLevel => "fs_upsample",
        }
    }

    fn targets(self) -> &'static [Option<wgpu::ColorTargetState>] {
        const fn plain(format: wgpu::TextureFormat) -> Option<wgpu::ColorTargetState> {
            Some(wgpu::ColorTargetState {
                format,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })
        }
        const HDR: &[Option<wgpu::ColorTargetState>] = &[const { plain(HDR_FORMAT) }; 1 + MAX_KEPT];
        const TWO: &[Option<wgpu::ColorTargetState>] = &[plain(HDR_FORMAT), plain(UNORM_FORMAT)];
        match self {
            Self::Accumulate | Self::SourceAndResponse => TWO,
            Self::Gather { kept } => &HDR[..=kept],
            _ => &HDR[..1],
        }
    }
}

/// The orders the most bounces keep: all but the last, which no frame bounces on.
pub(super) const MAX_KEPT: usize = rusty_components::Ssil::MAX_BOUNCES as usize - 1;

/// A normal's, as `n * 0.5 + 0.5`, and the response's.
pub(super) const UNORM_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

pub(super) struct StageInputs<'a> {
    pub uniform: &'a wgpu::Buffer,
    pub depth: &'a wgpu::TextureView,
    pub input: &'a wgpu::TextureView,
    pub prev: &'a wgpu::TextureView,
    pub prev_normal: &'a wgpu::TextureView,
    /// The gather's alone, as is `orders`: what it bounces past the first order.
    pub response: &'a wgpu::TextureView,
    pub orders: [&'a wgpu::TextureView; MAX_KEPT],
    /// The surface cache's light on this frame, read only beside one.
    pub cached: &'a wgpu::TextureView,
}

pub(crate) struct SsilPasses {
    layout: wgpu::BindGroupLayout,
    pipelines: [LazyPipeline; Stage::ALL.len()],
}

impl SsilPasses {
    pub(crate) fn new(device: &wgpu::Device, registry: &mut ShaderRegistry) -> Self {
        let shader = registry.load(device, "postfx/ssil.wgsl", "SSIL Shader");
        let beside = registry.load(device, "postfx/ssil_beside.wgsl", "SSIL Beside Shader");
        let d2 = wgpu::TextureViewDimension::D2;
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("SSIL Layout"),
            entries: &[
                uniform_entry(0, wgpu::ShaderStages::FRAGMENT),
                depth_entry(1, d2),
                texture_entry(2, d2),
                texture_entry(3, d2),
                texture_entry(4, d2),
                texture_entry(5, d2),
                texture_entry(6, d2),
                texture_entry(7, d2),
                texture_entry(8, d2),
                texture_entry(9, d2),
                texture_entry(10, d2),
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("SSIL Pipeline Layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = |stage: Stage| {
            let shader = match stage {
                Stage::BlurAlike | Stage::Level | Stage::UpsampleLevel => &beside,
                _ => &shader,
            };
            let (shader, layout) = (shader.clone(), pipeline_layout.clone());
            LazyPipeline::new(device, move |device| {
                let pass = Fullscreen {
                    label: stage.label(),
                    shader: &shader,
                    layout: &layout,
                    vs: "vs_fullscreen",
                    fs: stage.entry(),
                };
                pass.colour(device, stage.targets())
            })
        };
        Self {
            layout,
            pipelines: Stage::ALL.map(pipeline),
        }
    }

    pub(crate) fn lazy_pipelines(&self) -> impl Iterator<Item = &LazyPipeline> {
        self.pipelines.iter()
    }

    pub(super) fn record(
        &self,
        (device, encoder): (&wgpu::Device, &mut wgpu::CommandEncoder),
        stage: Stage,
        inputs: StageInputs,
        (targets, timer): (&[&wgpu::TextureView], &GpuTimer),
    ) {
        let view = wgpu::BindingResource::TextureView;
        let [first, second, third, fourth] = inputs.orders;
        let group = device.counted_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("SSIL Bind Group"),
            layout: &self.layout,
            entries: &[
                entry(0, inputs.uniform.as_entire_binding()),
                entry(1, view(inputs.depth)),
                entry(2, view(inputs.input)),
                entry(3, view(inputs.prev)),
                entry(4, view(inputs.prev_normal)),
                entry(5, view(inputs.response)),
                entry(6, view(first)),
                entry(7, view(second)),
                entry(8, view(third)),
                entry(9, view(fourth)),
                entry(10, view(inputs.cached)),
            ],
        });
        let attachments: Vec<_> = (targets.iter())
            .map(|&view| {
                Some(wgpu::RenderPassColorAttachment {
                    depth_slice: None,
                    view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })
            })
            .collect();
        let mut pass = encoder.counted_render_pass(&wgpu::RenderPassDescriptor {
            multiview_mask: None,
            label: Some(stage.label()),
            color_attachments: &attachments,
            depth_stencil_attachment: None,
            timestamp_writes: timer.writes(GpuPass::Ssil),
            occlusion_query_set: None,
        });
        pass.set_pipeline(self.pipelines[stage.index()].get());
        pass.set_bind_group(crate::gpu::ONLY_GROUP, &group, &[]);
        pass.draw(0..3, 0..1);
    }
}
