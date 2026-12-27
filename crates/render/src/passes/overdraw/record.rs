use super::{counts, drawn_by, Count, OverdrawTarget, FORMAT};
use crate::draw::resources::SolidResources;
use crate::gpu::bind_entry as entry;
use crate::gpu::fullscreen::color_pass;
use crate::gpu::groups;
use crate::gpu::ops::{CountedDevice as _, CountedEncoder as _};
use crate::gpu::pipelines::surface::SolidPass;
use crate::gpu::DEPTH_FORMAT;
use crate::postfx::PostFx;
use crate::timing::GpuPass;
use crate::{RenderView, Renderer};
use rusty_scene::view_mode::ViewMode;

fn make(device: &wgpu::Device, size: (u32, u32)) -> OverdrawTarget {
    let depth = device.counted_texture(&wgpu::TextureDescriptor {
        label: Some("Overdraw Depth"),
        size: wgpu::Extent3d {
            width: size.0,
            height: size.1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: DEPTH_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    OverdrawTarget {
        size,
        counts: PostFx::target(device, size.0, size.1, "Overdraw Count", FORMAT),
        depth: depth.create_view(&wgpu::TextureViewDescriptor::default()),
    }
}

/// The target at the scene's size, made when the mode first draws and again after a resize.
fn fit(device: &wgpu::Device, view: &mut RenderView) {
    let extent = view.post_fx.scene_hdr.texture.size();
    let size = (extent.width, extent.height);
    let target = view.post_fx.targets.get_or(|| make(device, size));
    if target.size != size {
        *target = make(device, size);
    }
}

const ZERO: wgpu::Color = wgpu::Color {
    r: 0.0,
    g: 0.0,
    b: 0.0,
    a: 0.0,
};

impl Renderer {
    /// The `"overdraw"` stage: counts the camera's opaque solids and translucents, or, in any
    /// other mode, drops the target.
    pub(crate) fn count_overdraw(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        view: &mut RenderView,
        (mode, is_first, prepass): (ViewMode, bool, bool),
        solids: &SolidResources,
    ) {
        if !drawn_by(mode) {
            view.post_fx.targets.remove::<OverdrawTarget>();
            return;
        }
        fit(&self.device, view);
        let target = view.post_fx.targets.get::<OverdrawTarget>();
        let target = target.expect("fitted above");
        let primed = self.primes_by(view, prepass);
        let load = match is_first {
            true => wgpu::LoadOp::Clear(ZERO),
            false => wgpu::LoadOp::Load,
        };
        let (depth, ops, kind) = match primed {
            true => (&view.depth_view, None, Count::Primed),
            false => (&target.depth, Some(crate::gpu::depth::CLEAR), Count::Drawn),
        };
        self.count_pass(
            encoder,
            (&target.counts.view, load, "Overdraw Opaque Pass"),
            (depth, ops),
            |pass, this| {
                let batches = (&solids.draws.opaque, solids.culled.as_ref());
                this.draw_solids(
                    pass,
                    batches,
                    SolidPass::Overdraw(&this.overdraw.standard, kind),
                );
                // In no prepass, but the depth it is primed by holds them.
                let debris = SolidPass::Overdraw(&this.overdraw.standard, kind);
                this.draw_batches(pass, &solids.draws.debris, debris);
            },
        );
        if solids.draws.transparent.is_empty() {
            return;
        }
        self.count_pass(
            encoder,
            (
                &target.counts.view,
                wgpu::LoadOp::Load,
                "Overdraw Glass Pass",
            ),
            (&view.depth_view, None),
            |pass, this| {
                let glass = SolidPass::Overdraw(&this.overdraw.standard, Count::Glass);
                this.draw_batches(pass, &solids.draws.transparent, glass);
            },
        );
    }

    fn count_pass<'a>(
        &'a self,
        encoder: &'a mut wgpu::CommandEncoder,
        (counts, load, label): (&wgpu::TextureView, wgpu::LoadOp<wgpu::Color>, &str),
        (depth, clear): (&wgpu::TextureView, Option<wgpu::LoadOp<f32>>),
        record: impl FnOnce(&mut wgpu::RenderPass<'a>, &'a Self),
    ) {
        let mut pass = encoder.counted_render_pass(&wgpu::RenderPassDescriptor {
            multiview_mask: None,
            label: Some(label),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                depth_slice: None,
                view: counts,
                resolve_target: None,
                ops: wgpu::Operations {
                    load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: depth,
                depth_ops: clear.map(|load| wgpu::Operations {
                    load,
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        pass.set_bind_group(groups::GLOBAL, &self.global_bind_group, &[]);
        pass.set_bind_group(groups::SCENE, &self.shadow_bind_group, &[]);
        record(&mut pass, self);
    }

    /// The `"overdraw_ramp"` stage: the count of the stack's last camera, on the ramp, over
    /// the frame.
    pub(crate) fn draw_overdraw_ramp(&self, encoder: &mut wgpu::CommandEncoder, view: &RenderView) {
        let Some(counts) = counts(view) else {
            return;
        };
        let passes = &self.overdraw;
        let group = self.device.counted_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Overdraw Ramp Inputs"),
            layout: &passes.ramp_layout,
            entries: &[entry(0, wgpu::BindingResource::TextureView(counts))],
        });
        let timed = ("Overdraw Ramp", &self.gpu_timer, GpuPass::Transparent);
        let mut pass = color_pass(
            encoder,
            timed,
            &view.post_fx.scene_hdr.view,
            wgpu::LoadOp::Load,
        );
        pass.set_pipeline(passes.ramp.get());
        pass.set_bind_group(crate::gpu::ONLY_GROUP, &group, &[]);
        pass.draw(0..3, 0..1);
    }
}
