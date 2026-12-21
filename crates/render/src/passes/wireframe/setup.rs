use super::{FEATURE, ID_FORMAT};
use crate::gpu::fullscreen::Fullscreen;
use crate::gpu::mesh::vertex_layout;
use crate::gpu::ops::CountedDevice as _;
use crate::gpu::pipelines::{FacedPipeline, Facing, LazyPipeline};
use crate::gpu::shaders::ShaderRegistry;
use std::sync::Arc;

/// The pipelines are built on a first line drawn, so a device without [`FEATURE`], which
/// cannot make the ID shader, never builds one.
pub(crate) struct WireframePasses {
    pub(super) ids: FacedPipeline,
    pub(super) alone: LazyPipeline,
    pub(super) over: LazyPipeline,
    pub(super) lines_layout: wgpu::BindGroupLayout,
    pub(crate) supported: bool,
}

impl WireframePasses {
    pub(crate) fn new(
        device: &wgpu::Device,
        registry: &mut ShaderRegistry,
        forward_layout: &wgpu::PipelineLayout,
        output_format: wgpu::TextureFormat,
    ) -> Self {
        let lines_layout = lines_layout(device);
        let mut load = |file: &str| Arc::new(registry.compose(file));
        let (ids_module, lines_module) = (load("wireframe/ids.wgsl"), load("wireframe/lines.wgsl"));
        // A pipeline per facing, as the outline mask has: a face the camera culled draws no
        // line and hides none.
        let ids = FacedPipeline::new(|facing| {
            let (module, layout) = (ids_module.clone(), forward_layout.clone());
            LazyPipeline::new(device, move |device| {
                let shader = shader_module(device, "Wireframe Id Shader", &module);
                ids_pipeline(device, (&shader, &layout), facing)
            })
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Wireframe Lines Pipeline Layout"),
            bind_group_layouts: &[Some(&lines_layout)],
            immediate_size: 0,
        });
        let line = |fs: &'static str| {
            let (module, layout) = (lines_module.clone(), pipeline_layout.clone());
            LazyPipeline::new(device, move |device| {
                let shader = shader_module(device, "Wireframe Lines Shader", &module);
                lines_pipeline(device, (&shader, &layout), (fs, output_format))
            })
        };
        Self {
            ids,
            alone: line("fs_alone"),
            over: line("fs_over"),
            lines_layout,
            supported: device.features().contains(FEATURE),
        }
    }

    /// Every pipeline, for the warm-up, only where the mode can be drawn: a dev build whose
    /// adapter has [`FEATURE`]. A shipped player never sets a mode, and the ID shader cannot
    /// be made without the feature.
    pub(crate) fn lazy_pipelines(&self) -> Vec<&LazyPipeline> {
        // lint: allow(gpu-default-only) only the warm-up reads it, so no rendered path differs
        if !cfg!(feature = "dev") || !self.supported {
            return Vec::new();
        }
        self.ids.lazies().chain([&self.alone, &self.over]).collect()
    }

    pub(super) fn lines_group(
        &self,
        device: &wgpu::Device,
        ids: &wgpu::TextureView,
    ) -> wgpu::BindGroup {
        device.counted_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Wireframe Lines Bind Group"),
            layout: &self.lines_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(ids),
            }],
        })
    }
}

fn ids_pipeline(
    device: &wgpu::Device,
    (shader, layout): (&wgpu::ShaderModule, &wgpu::PipelineLayout),
    facing: Facing,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("Wireframe Id Pipeline"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs_ids"),
            compilation_options: Default::default(),
            buffers: &[Some(vertex_layout())],
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some("fs_ids"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: ID_FORMAT,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: facing.primitive(wgpu::PrimitiveState::default()),
        depth_stencil: Some(wgpu::DepthStencilState {
            format: crate::gpu::DEPTH_FORMAT,
            depth_write_enabled: Some(true),
            depth_compare: Some(crate::gpu::depth::NEARER),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}

fn shader_module(device: &wgpu::Device, label: &str, module: &naga::Module) -> wgpu::ShaderModule {
    device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(label),
        source: wgpu::ShaderSource::Naga(std::borrow::Cow::Owned(module.clone())),
    })
}

fn lines_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Wireframe Lines Layout"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Uint,
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        }],
    })
}

fn lines_pipeline(
    device: &wgpu::Device,
    (shader, layout): (&wgpu::ShaderModule, &wgpu::PipelineLayout),
    (fs, format): (&'static str, wgpu::TextureFormat),
) -> wgpu::RenderPipeline {
    let target = wgpu::ColorTargetState {
        format,
        blend: None,
        write_mask: wgpu::ColorWrites::ALL,
    };
    Fullscreen {
        label: "Wireframe Lines Pipeline",
        shader,
        layout,
        vs: "vs_fullscreen",
        fs,
    }
    .colour(device, &[Some(target)])
}
