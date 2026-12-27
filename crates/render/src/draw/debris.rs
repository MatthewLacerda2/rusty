use super::batch::DrawBatch;
use super::pass::{scene_targets, PassClear, ScenePassFrame};
use crate::gpu::groups;
use crate::gpu::ops::CountedEncoder as _;
use crate::gpu::pipelines::Targets;
use crate::timing::GpuPass;
use crate::{RenderView, Renderer};

impl Renderer {
    /// More of the scene pass, drawn as grass is: with its targets, its scene group and no prepass.
    pub(crate) fn record_debris_pass(
        &self,
        view: &RenderView,
        encoder: &mut wgpu::CommandEncoder,
        (frame, scene): (&ScenePassFrame, &wgpu::BindGroup),
        debris: &[DrawBatch],
    ) {
        let onto = PassClear {
            color: None,
            ..frame.clear
        };
        let targets = scene_targets(view, frame, onto);
        let velocity = view.post_fx.motion.target_view().is_some();
        let drawn = Targets::of(velocity, frame.surface(view).is_some());
        let Some(solid_pass) = self.opaque_pass(view, frame, (drawn, None)).unprimed() else {
            return;
        };
        let mut pass = encoder.counted_render_pass(&wgpu::RenderPassDescriptor {
            multiview_mask: None,
            label: Some("Debris Pass"),
            color_attachments: &targets,
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &view.depth_view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: self.gpu_timer.writes(GpuPass::Forward),
            occlusion_query_set: None,
        });
        pass.set_bind_group(groups::GLOBAL, &self.global_bind_group, &[]);
        pass.set_bind_group(groups::SCENE, scene, &[]);
        self.draw_batches(&mut pass, debris, solid_pass);
    }
}
