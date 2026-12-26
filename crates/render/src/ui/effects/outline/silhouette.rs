//! The sharp outline a blur starts from. Its texels are sized to the blur, so a thin part is
//! smaller than one: the triangles are drawn once per tap of a grid within the texel, and summed.
//!
//! Green, what the glow is cut by, fills see-through glass but not a feathered edge. `ui.wgsl`
//! tells them apart by alpha's slope across the picture, so neither the glow's size nor the
//! texture's resolution matters: a fade to nothing within half the picture slopes by 2 or more,
//! flat glass by 0. Its step is wide enough to pass over a two-level grain.

use bytemuck::Zeroable as _;
use wgpu::util::DeviceExt as _;

use super::gpu::KEPT;
use super::Silhouette;
use crate::gpu::fullscreen::color_pass;
use crate::timing::GpuPass;
use crate::ui::pipeline::SOURCE_GROUP;
use crate::ui::vertex::{vertex_layout, UiVertex};
use crate::Renderer;

pub(super) fn silhouette_pipeline(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    layout: &wgpu::PipelineLayout,
) -> wgpu::RenderPipeline {
    let sum = wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::One,
        dst_factor: wgpu::BlendFactor::One,
        operation: wgpu::BlendOperation::Add,
    };
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("UI Outline Pipeline"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs_silhouette"),
            compilation_options: Default::default(),
            buffers: &[Some(vertex_layout())],
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some("fs_silhouette"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: KEPT,
                blend: Some(wgpu::BlendState {
                    color: sum,
                    alpha: sum,
                }),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}

impl Renderer {
    pub(super) fn draw_silhouette(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        of: &Silhouette,
        target: &wgpu::TextureView,
    ) {
        let step = |side: u32| 2.0 / (side * of.taps) as f32;
        let taps = [step(of.size.0), step(of.size.1), of.taps as f32, 0.0];
        let vertex = |c: &[u32; 4]| {
            let [x, y, u, v] = c.map(f32::from_bits);
            UiVertex {
                pos: [x, y],
                uv: [u, v],
                local: taps,
                ..UiVertex::zeroed()
            }
        };
        let vertices: Vec<UiVertex> = of.corners.iter().map(vertex).collect();
        let buffer = (self.device).create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("UI Outline Vertices"),
            contents: bytemuck::cast_slice(&vertices),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let ui = &self.ui_renderer;
        let path = of.texture.as_ref();
        let source = path.and_then(|p| ui.textures.get(p)).map(|(_, g)| g);
        let clear = wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT);
        let label = ("UI Outline Pass", &self.gpu_timer, GpuPass::Ui);
        let mut pass = color_pass(encoder, label, target, clear);
        pass.set_pipeline(ui.outlines.silhouette.get());
        pass.set_vertex_buffer(0, buffer.slice(..));
        pass.set_bind_group(SOURCE_GROUP, source.unwrap_or(&ui.white), &[]);
        pass.draw(0..vertices.len() as u32, 0..of.taps * of.taps);
    }
}
