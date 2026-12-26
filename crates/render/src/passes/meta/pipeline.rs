use crate::gpu::pipelines::cache::CachedDevice as _;
use wgpu::util::DeviceExt as _;

use super::cells::{Vertex, PAGE};
use crate::gpu::groups::Groups;
use crate::gpu::layout_entries::{storage_entry, uniform_entry};
use crate::gpu::ops::CountedDevice as _;
use crate::{CameraUniform, DrawUniform, Renderer};
use rusty_shadergen::assemble::{META_FRAGMENT, META_VERTEX};
use rusty_shadergen::params::ParamLayout;

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

/// What every sheet's draw shares.
pub(super) struct Fixed {
    layout: wgpu::PipelineLayout,
    draw_layout: wgpu::BindGroupLayout,
    draw: wgpu::Buffer,
    pub camera: wgpu::BindGroup,
}

fn entry(binding: u32, buffer: &wgpu::Buffer) -> wgpu::BindGroupEntry<'_> {
    wgpu::BindGroupEntry {
        binding,
        resource: buffer.as_entire_binding(),
    }
}

fn buffer(device: &wgpu::Device, usage: wgpu::BufferUsages, contents: &[u8]) -> wgpu::Buffer {
    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("Bake Meta Pass"),
        contents,
        usage,
    })
}

pub(super) fn storage(device: &wgpu::Device, contents: &[u8]) -> wgpu::Buffer {
    buffer(device, wgpu::BufferUsages::STORAGE, contents)
}

pub(super) fn vertex_buffer(device: &wgpu::Device, vertices: &[Vertex]) -> wgpu::Buffer {
    let bytes = bytemuck::cast_slice(vertices);
    buffer(device, wgpu::BufferUsages::VERTEX, bytes)
}

impl Fixed {
    pub fn new(r: &Renderer) -> Self {
        let device = &r.device;
        let layout_of = |entries: &[wgpu::BindGroupLayoutEntry]| {
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Bake Meta Pass"),
                entries,
            })
        };
        let stages = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let camera_layout = layout_of(&[uniform_entry(0, stages)]);
        let draw_layout = layout_of(&[uniform_entry(0, stages), storage_entry(4, stages)]);
        let groups = Groups {
            global: &camera_layout,
            scene: None,
            material: Some(&r.material_layout),
            draw: &draw_layout,
        };
        let layout = groups.layout(device, "Bake Meta Pass");
        let uniform = wgpu::BufferUsages::UNIFORM;
        // The clock at 0, no mip bias; `material` 0 is the record its group binds.
        let still: CameraUniform = bytemuck::Zeroable::zeroed();
        let first: DrawUniform = bytemuck::Zeroable::zeroed();
        let still = buffer(device, uniform, bytemuck::bytes_of(&still));
        let draw = buffer(device, uniform, bytemuck::bytes_of(&first));
        let camera = device.counted_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Bake Meta Pass Camera"),
            layout: &camera_layout,
            entries: &[entry(0, &still)],
        });
        Self {
            layout,
            draw_layout,
            draw,
            camera,
        }
    }

    pub fn uniform(&self, device: &wgpu::Device, contents: &[u8]) -> wgpu::Buffer {
        buffer(device, wgpu::BufferUsages::UNIFORM, contents)
    }

    pub fn draw_group(&self, device: &wgpu::Device, record: &wgpu::Buffer) -> wgpu::BindGroup {
        device.counted_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Bake Meta Pass Draw"),
            layout: &self.draw_layout,
            entries: &[entry(0, &self.draw), entry(4, record)],
        })
    }
}

pub(super) struct Look {
    pub pipeline: wgpu::RenderPipeline,
    pub params: ParamLayout,
}

impl Look {
    pub fn of(r: &Renderer, fixed: &Fixed, shader: Option<&str>) -> Self {
        let build = |module: &_| pipeline(&r.device, &fixed.layout, module);
        let (pipeline, params) = r.surface_shaders.meta_look(&r.device, shader, build);
        Self { pipeline, params }
    }
}

fn pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
) -> wgpu::RenderPipeline {
    let attributes = wgpu::vertex_attr_array![
        0 => Float32x2, 1 => Float32x3, 2 => Float32x3, 3 => Float32x2, 4 => Unorm8x4
    ];
    let target = Some(wgpu::ColorTargetState::from(FORMAT));
    device.cached_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("Bake Meta Pass"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some(META_VERTEX),
            compilation_options: Default::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: size_of::<Vertex>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &attributes,
            })],
        },
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some(META_FRAGMENT),
            compilation_options: Default::default(),
            targets: &[target.clone(), target],
        }),
        multiview_mask: None,
        cache: None,
    })
}

/// Albedo, then emission.
pub(super) fn targets(device: &wgpu::Device) -> [wgpu::Texture; 2] {
    let target = |label| {
        device.counted_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: PAGE,
                height: PAGE,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        })
    };
    [target("Bake Meta Albedo"), target("Bake Meta Emission")]
}
