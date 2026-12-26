use crate::gpu::ops::{CountedDevice as _, CountedEncoder as _};
use crate::ui::pipeline::{BATCH_GROUP, CANVAS_GROUP, SOURCE_GROUP};
use glam::Mat4;

use super::cache::UiViewCache;
use super::effects::GroupKey;
use super::pipeline::{self, UiPass};
use crate::gpu::grow_buffer::GrowBuffer;
use crate::gpu::layout_entries::dynamic_uniform_entry;
use crate::gpu::pipelines::LazyPipeline;
use crate::gpu::uniforms::FogUniform;
use crate::timing::{GpuPass, GpuTimer};
use crate::{RenderView, Renderer};
use rusty_components::UiBlend;
use rusty_scene::Camera;
use rusty_ui::CanvasSpace;

/// One world canvas's placement for one camera; mirrors `ui.wgsl`'s `WorldUi`: change both
/// together.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct WorldUiUniform {
    view_proj: [f32; 16],
    to_world: [f32; 16],
    eye: [f32; 4],
    fog: FogUniform,
}

pub(crate) struct WorldUiPipeline {
    pub(super) layout: wgpu::BindGroupLayout,
    pipelines: Vec<LazyPipeline>,
}

impl WorldUiPipeline {
    pub(crate) fn new(
        device: &wgpu::Device,
        shader: &wgpu::ShaderModule,
        shared: &[&wgpu::BindGroupLayout; 2],
    ) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("World UI Layout"),
            entries: &[dynamic_uniform_entry(
                0,
                wgpu::ShaderStages::VERTEX_FRAGMENT,
                std::mem::size_of::<WorldUiUniform>() as u64,
            )],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("World UI Pipeline Layout"),
            bind_group_layouts: &[Some(shared[0]), Some(shared[1]), Some(&layout)],
            immediate_size: 0,
        });
        let lazy = |mode| {
            let (shader, layout) = (shader.clone(), pipeline_layout.clone());
            LazyPipeline::new(device, move |device| {
                let shader = ("World UI Pipeline", &shader, &layout);
                pipeline::build(device, shader, UiPass::World, mode)
            })
        };
        let pipelines = UiBlend::ALL.into_iter().map(lazy).collect();
        Self { layout, pipelines }
    }

    pub(super) fn pipeline(&self, mode: UiBlend) -> Option<&wgpu::RenderPipeline> {
        let lazy = self.pipelines.get(super::blend::index(mode))?;
        Some(lazy.get())
    }

    pub(super) fn lazy(&self) -> impl Iterator<Item = &LazyPipeline> {
        self.pipelines.iter()
    }
}

pub(crate) struct WorldUniforms {
    buffer: GrowBuffer,
    group: wgpu::BindGroup,
}

impl Renderer {
    /// `view_proj` is the one the solids drew with (`CameraCtx::view_proj`, jittered
    /// under TAA), not the camera's: a canvas is depth-tested against them.
    pub(crate) fn draw_world_ui(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        view: &mut RenderView,
        cam: &Camera,
        view_proj: Mat4,
        fog: FogUniform,
    ) {
        let mut items = world_items(&view.ui, cam);
        if items.is_empty() {
            return;
        }
        items.sort_by(|a, b| b.0.total_cmp(&a.0));
        let align = self.device.limits().min_uniform_buffer_offset_alignment as usize;
        let slot = std::mem::size_of::<WorldUiUniform>();
        let stride = slot.next_multiple_of(align);
        let mut bytes = Vec::new();
        let mut draws = Vec::new();
        for &(_, i, to_world) in &items {
            let u = WorldUiUniform {
                view_proj: view_proj.to_cols_array(),
                to_world: to_world.to_cols_array(),
                eye: cam.position.extend(1.0).to_array(),
                fog,
            };
            draws.push((i, bytes.len() as u32));
            bytes.extend_from_slice(bytemuck::bytes_of(&u));
            bytes.resize(bytes.len() + stride - slot, 0);
        }
        self.upload_world_uniforms(view, &bytes);
        view.ui.drawn += items.len();
        self.encode_world_ui(encoder, view, &draws);
    }

    fn upload_world_uniforms(&self, view: &mut RenderView, bytes: &[u8]) {
        let layout = &self.ui_renderer.world.layout;
        let slot = std::mem::size_of::<WorldUiUniform>() as u64;
        let bind = |buffer: &wgpu::Buffer| {
            self.device.counted_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("World UI Uniforms"),
                layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer,
                        offset: 0,
                        size: wgpu::BufferSize::new(slot),
                    }),
                }],
            })
        };
        match &mut view.ui.world {
            Some(w) => {
                if w.buffer.upload(&self.device, &self.queue, bytes) {
                    w.group = bind(w.buffer.buffer());
                }
            }
            None => {
                let usage = wgpu::BufferUsages::UNIFORM;
                let mut buffer = GrowBuffer::new(&self.device, "World UI Uniforms", usage);
                buffer.upload(&self.device, &self.queue, bytes);
                let group = bind(buffer.buffer());
                view.ui.world = Some(WorldUniforms { buffer, group });
            }
        }
    }

    fn encode_world_ui(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        view: &mut RenderView,
        draws: &[(usize, u32)],
    ) {
        let ui = &self.ui_renderer;
        let batches = |i| view.ui.canvas(i).mesh.batches.iter();
        let keys: Vec<_> = draws
            .iter()
            .flat_map(|&(i, _)| batches(i).map(|b| GroupKey::of(b, None)))
            .collect();
        self.batch_groups(&mut view.ui.effects, keys);
        let view = &*view;
        let Some(uniforms) = view.ui.world.as_ref() else {
            return;
        };
        {
            let mut pass = world_pass(encoder, view, &self.gpu_timer);
            let mut blend = None;
            for &(i, offset) in draws {
                let canvas = view.ui.canvas(i);
                pass.set_vertex_buffer(0, canvas.buffer.slice(..));
                pass.set_bind_group(CANVAS_GROUP, &uniforms.group, &[offset]);
                for (b, batch) in canvas.mesh.batches.iter().enumerate() {
                    ui.bind_batch(&mut pass, (&view.ui, i, b), UiPass::World, &mut blend);
                    let slot = view.ui.effects.batch_offset(i, b);
                    pass.set_bind_group(
                        SOURCE_GROUP,
                        ui.source_group(&view.ui.effects, &batch.source),
                        &[],
                    );
                    pass.set_bind_group(
                        BATCH_GROUP,
                        view.ui.effects.group(&GroupKey::of(batch, None)),
                        &[slot],
                    );
                    pass.draw(batch.range.clone(), 0..1);
                }
            }
        }
    }
}

fn world_pass<'e>(
    encoder: &'e mut wgpu::CommandEncoder,
    view: &'e RenderView,
    timer: &GpuTimer,
) -> wgpu::RenderPass<'e> {
    encoder.counted_render_pass(&wgpu::RenderPassDescriptor {
        multiview_mask: None,
        label: Some("World UI Pass"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            depth_slice: None,
            view: &view.post_fx.scene_hdr.view,
            resolve_target: None,
            ops: keep(),
        })],
        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
            view: &view.depth_view,
            depth_ops: Some(keep()),
            stencil_ops: None,
        }),
        timestamp_writes: timer.writes(GpuPass::Ui),
        occlusion_query_set: None,
    })
}

fn keep<T>() -> wgpu::Operations<T> {
    wgpu::Operations {
        load: wgpu::LoadOp::Load,
        store: wgpu::StoreOp::Store,
    }
}

fn world_items(cache: &UiViewCache, cam: &Camera) -> Vec<(f32, usize, Mat4)> {
    cache
        .places()
        .enumerate()
        .filter_map(|(i, place)| {
            let CanvasSpace::World(m) = place.space else {
                return None;
            };
            if !cam.renders_layer(place.layer) {
                return None;
            }
            let half = place.size * 0.5;
            let ndc = Mat4::from_translation(half.extend(0.0)) * Mat4::from_scale(half.extend(1.0));
            let centre = m.transform_point3(half.extend(0.0));
            Some((centre.distance(cam.position), i, m * ndc))
        })
        .collect()
}

#[cfg(test)]
#[path = "world_tests.rs"]
mod world_tests;
