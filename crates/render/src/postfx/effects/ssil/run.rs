use super::pass::{Stage, StageInputs, MAX_KEPT};
use super::targets::{History, SsilTargets};
use super::{Previous, SsilFrame};
use crate::draw::camera::CameraCtx;
use crate::gpu::ops::CountedQueue as _;
use crate::postfx::effects::surface_cache::SurfaceCache;
use crate::{RenderView, Renderer};

impl Renderer {
    /// Over the depth the prepass left.
    pub(crate) fn record_ssil(
        &mut self,
        view: &mut RenderView,
        encoder: &mut wgpu::CommandEncoder,
        frame: &SsilFrame,
    ) {
        let size = view.scene_size();
        let full = (size.width, size.height);
        let divisor = frame.plan.quality.resolution_divisor;
        let device = &self.device;
        let t = view
            .post_fx
            .targets
            .get_or(|| SsilTargets::new(device, full, divisor));
        if !t.matches(full, divisor) {
            *t = SsilTargets::new(device, full, divisor);
        }
        t.fit_bounces(device, frame.plan.bounces);
        t.fit_level(device, frame.plan.beside.is_some());
        let kept = t.history.filter(|h| frame.key.continues(&h.key));
        let prev = kept.map(|h| h.camera.shifted(frame.key.moved_since(&h.key)));
        t.history = t.history.filter(|_| prev.is_some());
        t.current = 1 - t.current;
        t.index = (t.index + 1) % 64;
        let uniform = frame.uniform(prev, t.index);
        let t = view
            .post_fx
            .targets
            .get::<SsilTargets>()
            .expect("made above");
        let cache = view.post_fx.targets.get::<SurfaceCache>();
        let cached = cache.and_then(SurfaceCache::full);
        self.queue
            .counted_write_buffer(&t.uniform, 0, bytemuck::bytes_of(&uniform));
        self.record_stages(encoder, (&view.depth_view, cached), t);
        let (w, h) = t.raw_size();
        let samples = u64::from(frame.plan.quality.samples);
        self.frame_counters.ssil_samples += u64::from(w) * u64::from(h) * samples;
    }

    fn record_stages(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        (depth, cached): (&wgpu::TextureView, Option<&wgpu::TextureView>),
        t: &SsilTargets,
    ) {
        let (device, passes, timer) = (&self.device, &self.post_passes.ssil, &self.gpu_timer);
        let [normal, last_normal] = [&t.normals[t.current].view, &t.normals[1 - t.current].view];
        let cached = cached.unwrap_or(self.opaque_copy.fallback().texture);
        let stage = |encoder: &mut wgpu::CommandEncoder, stage, (input, prev), targets: &[_]| {
            let inputs = StageInputs {
                uniform: &t.uniform,
                depth,
                input,
                prev,
                // The accumulate writes this frame's.
                prev_normal: if matches!(stage, Stage::Level | Stage::UpsampleLevel) {
                    normal
                } else {
                    last_normal
                },
                response: t.response.as_ref().map_or(&t.source.view, |r| &r.view),
                orders: t.last_orders(&t.source.view),
                cached,
            };
            passes.record((device, encoder), stage, inputs, (targets, timer));
        };
        let (source, raw, blurred) = (&t.source.view, &t.raw.view, &t.blurred.view);
        let [result, last] = [&t.results[t.current].view, &t.results[1 - t.current].view];
        let orders = t.orders.iter().map(|o| &o[t.current].view);
        let gathered: Vec<_> = std::iter::once(raw).chain(orders).collect();
        let kept = t.orders.len();
        stage(encoder, Stage::Gather { kept }, (source, last), &gathered);
        let blur = if t.level.is_some() {
            Stage::BlurAlike
        } else {
            Stage::Blur
        };
        stage(encoder, blur, (raw, raw), &[blurred]);
        stage(
            encoder,
            Stage::Accumulate,
            (blurred, last),
            &[result, normal],
        );
        let (bounce, upsample) = match &t.level {
            Some(level) => {
                stage(encoder, Stage::Level, (result, result), &[&level.view]);
                (&level.view, Stage::UpsampleLevel)
            }
            None => (result, Stage::Upsample),
        };
        if let Some(full) = &t.full {
            stage(encoder, upsample, (bounce, bounce), &[&full.view]);
        }
    }

    pub(crate) fn keep_ssil_source(&self, view: &mut RenderView, ctx: &mut CameraCtx) {
        let Some(frame) = ctx.ssil else {
            return;
        };
        if let Some(t) = view.post_fx.targets.get_mut::<SsilTargets>() {
            let scene = &view.post_fx.scene_hdr.view;
            let inputs = StageInputs {
                uniform: &t.uniform,
                depth: &view.depth_view,
                input: scene,
                prev: scene,
                prev_normal: scene,
                response: scene,
                orders: [scene; MAX_KEPT],
                cached: scene,
            };
            let gpu = (&self.device, ctx.commands.encoder());
            let (stage, targets) = match &t.response {
                Some(response) => (
                    Stage::SourceAndResponse,
                    vec![&t.source.view, &response.view],
                ),
                None => (Stage::Source, vec![&t.source.view]),
            };
            let target = (&targets[..], &self.gpu_timer);
            (self.post_passes.ssil).record(gpu, stage, inputs, target);
            let camera = Previous {
                view_proj: frame.view_proj,
                eye: frame.eye,
            };
            t.history = Some(History {
                key: frame.key,
                camera,
            });
        }
    }
}
