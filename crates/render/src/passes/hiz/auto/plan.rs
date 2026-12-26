//! Which way each camera goes this frame, decided before its solids are gathered, and what
//! `Debug.Stats` says of it.

use super::super::{HiZ, FEATURE};
use super::{whole, AutoCull, Load};
use crate::draw::batch::OpaqueOrder;
use crate::draw::camera::CameraCtx;
use crate::motion::HistoryKey;
use crate::{RenderView, Renderer};
use rusty_core::frame_stats::{CullWhy, OcclusionCamera};
use rusty_core::settings::quality::GpuOcclusionCulling;

impl Renderer {
    /// The primed order whether or not this frame primes, so a tie in depth falls the same way.
    pub(crate) fn opaque_order(&self, view: &RenderView) -> OpaqueOrder {
        OpaqueOrder::primed(self.primes_by(view, true))
    }

    pub(crate) fn plan_cull(&mut self, view: &mut RenderView, ctx: &mut CameraCtx) {
        let idx = ctx.uniform.stack[0] as usize;
        self.hiz.chosen = false;
        let auto = self.quality.gpu_occlusion_culling == GpuOcclusionCulling::Auto;
        ctx.cull_why = match (self.device.features().contains(FEATURE), auto) {
            (false, _) => CullWhy::Unsupported,
            _ if !ctx.cam.use_occlusion_culling => CullWhy::CameraFlag,
            (true, true) if !self.capture.static_only => self.choose_cull(view, ctx, idx),
            _ if self.quality.gpu_occlusion_culling == GpuOcclusionCulling::On => CullWhy::On,
            _ => CullWhy::Off,
        };
        if !auto || !ctx.cam.use_occlusion_culling {
            if let Some(auto) = view.hiz.auto.get_mut(idx) {
                *auto = AutoCull::default();
            }
        }
    }

    fn choose_cull(&mut self, view: &mut RenderView, ctx: &CameraCtx, idx: usize) -> CullWhy {
        while view.hiz.auto.len() <= idx {
            view.hiz.auto.push(AutoCull::default());
        }
        let auto = &mut view.hiz.auto[idx];
        let mut cam = view.hiz.cameras.get_mut(idx);
        let jumped = auto.arrive(HistoryKey::new(ctx.scene, entity(ctx, idx)));
        if let Some(cam) = cam.as_deref_mut() {
            if jumped {
                cam.forget_reads();
            } else if auto.answers() {
                auto.judge(cam.finish_reads(&self.device), self.hiz.pays);
            }
        }
        // Unjittered: TAA's own shift is no other view.
        let why = auto.choose(ctx.cam.build_view_projection(1.0), self.hiz.pays);
        self.hiz.chosen = why.culls();
        if why == CullWhy::Trial {
            if let Some(cam) = cam {
                cam.start_over();
            }
        }
        why
    }

    pub(in super::super) fn report_cull(
        &mut self,
        view: &mut RenderView,
        ctx: &mut CameraCtx,
        ran: bool,
    ) {
        if self.capture.static_only {
            return;
        }
        let idx = ctx.uniform.stack[0] as usize;
        let opaque = &ctx.solids.draws.opaque;
        let triangles = whole(opaque, ctx.screen_space());
        let instances = opaque.last().map_or(0, |b| b.instances.end);
        let enough = instances >= self.hiz.min_instances || self.draws_clustered(&ctx.solids.draws);
        ctx.solids.offers = triangles;
        let auto = view.hiz.auto.get_mut(idx);
        let saved = auto.and_then(|auto| {
            auto.drew(Load { triangles, enough });
            auto.saved
        });
        let why = match (ctx.cull_why.culls(), ran, instances) {
            (true, false, 0) => CullWhy::NothingOpaque,
            (true, false, _) => CullWhy::FewObjects,
            _ => ctx.cull_why,
        };
        self.occlusion_cameras.push(OcclusionCamera {
            camera: entity(ctx, idx),
            ran,
            why,
            triangles,
            saved,
        });
    }
}

/// A capture's cameras have none.
fn entity(ctx: &CameraCtx, idx: usize) -> Option<u32> {
    ctx.stack.entities.get(idx).copied().flatten()
}

impl HiZ {
    /// The counts of camera `idx`'s frame are on their way: `Auto` will want them.
    pub(in super::super) fn ask(&self, auto: &mut [AutoCull], idx: usize, whole: u64) {
        if self.chosen {
            auto[idx].ask(whole);
        }
    }
}
