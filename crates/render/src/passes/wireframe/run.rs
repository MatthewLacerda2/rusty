use super::targets::WireframeTargets;
use crate::draw::resources::SolidResources;
use crate::gpu::draw_buffers::DrawBuffers;
use crate::gpu::groups;
use crate::gpu::ops::CountedEncoder as _;
use crate::timing::GpuPass;
use crate::{RenderView, Renderer};
use rusty_scene::view_mode::ViewMode;

impl Renderer {
    /// The mode's lines over `output`, which holds the camera's image. Every solid the
    /// camera drew goes into the ID pass, opaque and transparent, with no hiz cull: what a
    /// camera hid by depth the ID pass's own depth test hides again.
    pub(crate) fn draw_wireframe(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        view: &mut RenderView,
        solids: &SolidResources,
        (mode, output): (ViewMode, &wgpu::TextureView),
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
        self.record_ids(encoder, targets, solids);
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
    ) {
        let mut pass = encoder.counted_render_pass(&wgpu::RenderPassDescriptor {
            multiview_mask: None,
            label: Some("Wireframe Id Pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                depth_slice: None,
                view: &targets.ids,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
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
        pass.set_pipeline(self.wireframe.ids.get());
        pass.set_bind_group(groups::GLOBAL, &self.global_bind_group, &[]);
        // The ID pass reads nothing from the scene group; the no-AO one satisfies the layout.
        pass.set_bind_group(groups::SCENE, &self.shadow_bind_group, &[]);
        let draws = &solids.draws;
        for batch in draws.opaque.iter().chain(draws.transparent.iter()) {
            let Some(gpu_mesh) = self.gpu_mesh_of(batch.key.mesh) else {
                continue;
            };
            pass.set_vertex_buffer(0, gpu_mesh.vertex_buffer.slice(..));
            pass.set_index_buffer(gpu_mesh.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
            let offsets = DrawBuffers::offsets(batch.uniform_slot);
            pass.set_bind_group(groups::DRAW, self.draw_buffers.bind_group(), &offsets);
            pass.set_bind_group(
                groups::MATERIAL,
                self.materials.group(batch.key.material),
                &[],
            );
            pass.draw_indexed(batch.key.indices.range(), 0, batch.instances.clone());
        }
    }
}

fn warn_once() {
    static TOLD: std::sync::Once = std::sync::Once::new();
    TOLD.call_once(|| {
        log::warn!("[Wireframe] the view modes draw no lines: this GPU lacks primitive-index");
    });
}
