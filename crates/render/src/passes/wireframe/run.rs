use super::targets::WireframeTargets;
use crate::draw::batch::FrameDraws;
use crate::draw::resources::SolidResources;
use crate::gpu::draw_buffers::DrawBuffers;
use crate::gpu::groups;
use crate::gpu::ops::CountedEncoder as _;
use crate::timing::GpuPass;
use crate::{RenderView, Renderer};
use rusty_scene::view_mode::ViewMode;

/// Where a camera stands in its stack.
#[derive(Clone, Copy)]
pub(crate) struct Turn {
    pub last: bool,
    pub overlay: bool,
}

impl Renderer {
    /// One camera's turn: its solids, opaque and transparent, go into the ID target with no
    /// hiz cull (the ID pass's depth test hides again what depth hid). The last camera then
    /// draws the lines over `output`.
    pub(crate) fn draw_wireframe(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        view: &mut RenderView,
        solids: &SolidResources,
        (mode, output): (ViewMode, &wgpu::TextureView),
        turn: Turn,
    ) {
        if !self.wireframe.supported {
            warn_once();
            return;
        }
        let size = view.scene_size();
        if !view
            .wireframe
            .as_ref()
            .is_some_and(|t| t.matches(size.width, size.height))
        {
            let targets =
                WireframeTargets::new(&self.device, &self.wireframe, size.width, size.height);
            view.wireframe = Some(targets);
        }
        let targets = view.wireframe.as_ref().expect("allocated above");
        self.record_ids(encoder, targets, solids, turn.overlay);
        if !turn.last {
            return;
        }
        let pipeline = match mode {
            ViewMode::WIREFRAME => &self.wireframe.alone,
            _ => &self.wireframe.over,
        };
        let mut pass = encoder.counted_render_pass(&wgpu::RenderPassDescriptor {
            multiview_mask: None,
            label: Some("Wireframe Lines Pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                depth_slice: None,
                view: output,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: self.gpu_timer.writes(GpuPass::Outline),
            occlusion_query_set: None,
        });
        pass.set_pipeline(pipeline.get());
        pass.set_bind_group(crate::gpu::ONLY_GROUP, &targets.group, &[]);
        pass.draw(0..3, 0..1);
    }

    fn record_ids(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        targets: &WireframeTargets,
        solids: &SolidResources,
        overlay: bool,
    ) {
        // An overlay keeps the IDs under it; any other camera replaces the image.
        let ids = match overlay {
            true => wgpu::LoadOp::Load,
            false => wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
        };
        let mut pass = encoder.counted_render_pass(&wgpu::RenderPassDescriptor {
            multiview_mask: None,
            label: Some("Wireframe Id Pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                depth_slice: None,
                view: &targets.ids,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: ids,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &targets.depth,
                depth_ops: Some(wgpu::Operations {
                    load: crate::gpu::depth::CLEAR,
                    store: wgpu::StoreOp::Discard,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: self.gpu_timer.writes(GpuPass::Outline),
            occlusion_query_set: None,
        });
        pass.set_bind_group(groups::GLOBAL, &self.global_bind_group, &[]);
        // The ID pass reads nothing from the scene group; the no-AO one satisfies the layout.
        pass.set_bind_group(groups::SCENE, &self.shadow_bind_group, &[]);
        self.draw_ids(&mut pass, &solids.draws);
    }

    fn draw_ids(&self, pass: &mut wgpu::RenderPass, draws: &FrameDraws) {
        let mut bound = None;
        let own = self.draw_buffers.bind_group();
        let solids = draws.opaque.iter().chain(&draws.transparent);
        let solids = solids.chain(&draws.debris);
        let grass = draws.opaque.grass.bound();
        for (batch, group) in solids.map(|b| (b, own)).chain(grass) {
            let gpu = &self.particle_renderer.gpu;
            let emitter = batch.key.emitter.map(|key| gpu.solid_draw(key));
            if emitter.is_some_and(|drawn| drawn.is_none()) {
                continue;
            }
            let emitter = emitter.flatten();
            let Some(gpu_mesh) = self.gpu_mesh_of(batch.key.mesh) else {
                continue;
            };
            if bound != Some(batch.key.facing) {
                pass.set_pipeline(self.wireframe.ids.get(batch.key.facing));
                bound = Some(batch.key.facing);
            }
            pass.set_vertex_buffer(0, gpu_mesh.vertex_buffer.slice(..));
            pass.set_index_buffer(gpu_mesh.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
            let offsets = DrawBuffers::offsets(batch.uniform_slot);
            let group = emitter.map_or(group, |(own, _)| own);
            pass.set_bind_group(groups::DRAW, group, &offsets);
            pass.set_bind_group(
                groups::MATERIAL,
                self.materials.group(batch.key.material),
                &[],
            );
            match emitter {
                Some((_, args)) => pass.draw_indexed_indirect(args, 0),
                None => {
                    pass.draw_indexed(batch.key.indices.range(), 0, batch.instances.clone());
                }
            }
        }
    }
}

fn warn_once() {
    static TOLD: std::sync::Once = std::sync::Once::new();
    TOLD.call_once(|| {
        log::warn!("[Wireframe] the view modes draw no lines: this GPU lacks primitive-index");
    });
}
