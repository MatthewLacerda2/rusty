use super::{add, FORMAT};
use crate::gpu::fullscreen::Fullscreen;
use crate::gpu::layout_entries::texture_entry;
use crate::gpu::mesh::vertex_layout;
use crate::gpu::pipelines::{FacedPipeline, LazyPipeline};
use crate::gpu::shaders::ShaderRegistry;
use crate::gpu::DEPTH_FORMAT;
use crate::postfx::HDR_FORMAT;

pub(crate) struct OverdrawPasses {
    /// Opaque solids after a prepass: the forward pass's primed test, depth read-only.
    pub primed: FacedPipeline,
    /// Opaque solids with no prepass: in draw order against the depth so far.
    pub drawn: FacedPipeline,
    /// Translucents: tested against the opaque depth, none written.
    pub glass: FacedPipeline,
    pub(super) ramp_layout: wgpu::BindGroupLayout,
    pub(super) ramp: LazyPipeline,
}

fn counting(
    label: &'static str,
    write: bool,
    compare: wgpu::CompareFunction,
) -> impl Fn(
    &wgpu::Device,
    &wgpu::ShaderModule,
    &wgpu::PipelineLayout,
    crate::gpu::pipelines::Facing,
) -> wgpu::RenderPipeline
       + Clone
       + Send
       + Sync
       + 'static {
    move |device, shader, layout, facing| {
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(label),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module: shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[Some(vertex_layout())],
            },
            fragment: Some(wgpu::FragmentState {
                module: shader,
                entry_point: Some("fs_overdraw"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: FORMAT,
                    blend: Some(add()),
                    write_mask: wgpu::ColorWrites::RED,
                })],
            }),
            primitive: facing.primitive(wgpu::PrimitiveState::default()),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(write),
                depth_compare: Some(compare),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        })
    }
}

impl OverdrawPasses {
    /// `shader` is the forward shader and `layout` its pipeline layout: the vertex stage and
    /// every bind group the draws set are the forward pass's.
    pub(crate) fn new(
        device: &wgpu::Device,
        shader: &wgpu::ShaderModule,
        layout: &wgpu::PipelineLayout,
        registry: &mut ShaderRegistry,
    ) -> Self {
        use crate::gpu::depth::{NEARER, NEARER_OR_EQUAL};
        let ramp_shader = registry.load(device, "overdraw_ramp.wgsl", "Overdraw Ramp Shader");
        let ramp_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Overdraw Ramp Layout"),
            entries: &[texture_entry(0, wgpu::TextureViewDimension::D2)],
        });
        let ramp_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Overdraw Ramp Pipeline Layout"),
            bind_group_layouts: &[Some(&ramp_layout)],
            immediate_size: 0,
        });
        let ramp = LazyPipeline::new(device, move |device| {
            let target = wgpu::ColorTargetState {
                format: HDR_FORMAT,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            };
            Fullscreen {
                label: "Overdraw Ramp Pipeline",
                shader: &ramp_shader,
                layout: &ramp_pipeline_layout,
                vs: "vs_fullscreen",
                fs: "fs_ramp",
            }
            .colour(device, &[Some(target)])
        });
        Self {
            primed: FacedPipeline::lazy(
                device,
                shader,
                layout,
                counting("Overdraw Primed Pipeline", false, NEARER_OR_EQUAL),
            ),
            drawn: FacedPipeline::lazy(
                device,
                shader,
                layout,
                counting("Overdraw Pipeline", true, NEARER),
            ),
            glass: FacedPipeline::lazy(
                device,
                shader,
                layout,
                counting("Overdraw Glass Pipeline", false, NEARER),
            ),
            ramp_layout,
            ramp,
        }
    }

    pub(crate) fn lazies(&self) -> impl Iterator<Item = &LazyPipeline> {
        let faced = [&self.primed, &self.drawn, &self.glass];
        faced
            .into_iter()
            .flat_map(FacedPipeline::lazies)
            .chain(std::iter::once(&self.ramp))
    }
}
