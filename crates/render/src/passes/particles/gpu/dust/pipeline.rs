use rusty_shadergen::assemble::DUST_FRAGMENT;

use super::uniform::DustUniform;
use crate::gpu::bind_layouts::shadow_entries;
use crate::gpu::layout_entries::{dynamic_uniform_entry, writable_storage_entry};
use crate::gpu::mesh::vertex_layout;
use crate::gpu::pipelines::cache::CachedDevice as _;
use crate::gpu::pipelines::{FacedPipeline, Facing};
use crate::gpu::DEPTH_FORMAT;

/// The scene group with the births' three bindings after its own.
pub(crate) fn dust_entries() -> Vec<wgpu::BindGroupLayoutEntry> {
    let fragment = wgpu::ShaderStages::FRAGMENT;
    let size = std::mem::size_of::<DustUniform>() as u64;
    let mut entries = shadow_entries();
    entries.extend([
        dynamic_uniform_entry(9, fragment, size),
        writable_storage_entry(10, fragment),
        writable_storage_entry(11, fragment),
    ]);
    entries
}

pub(crate) fn dust_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Dissolve Births Layout"),
        entries: &dust_entries(),
    })
}

/// A dissolving surface module's own, as its blocks shade it.
pub(crate) fn dust_pipelines(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    layout: &wgpu::PipelineLayout,
) -> FacedPipeline {
    FacedPipeline::lazy(device, shader, layout, build)
}

/// It draws nothing: its fragments only write particles, where the opaque scene does not hide
/// them.
fn build(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    layout: &wgpu::PipelineLayout,
    facing: Facing,
) -> wgpu::RenderPipeline {
    device.cached_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("Dissolve Births Pipeline"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs_main"),
            compilation_options: Default::default(),
            buffers: &[Some(vertex_layout())],
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some(DUST_FRAGMENT),
            compilation_options: Default::default(),
            targets: &[],
        }),
        primitive: facing.primitive(wgpu::PrimitiveState::default()),
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(false),
            depth_compare: Some(crate::gpu::depth::NEARER_OR_EQUAL),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}
