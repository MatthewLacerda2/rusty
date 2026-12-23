use super::passes::{Step, FRAME, OWN};
use super::targets::{Sized, SurfaceCache, CHUNK};
use super::uniform::{grid, CacheUniform, Eye};
use super::{draws, RAYS};
use crate::draw::camera::CameraCtx;
use crate::gpu::ops::{CountedEncoder as _, CountedQueue as _};
use crate::motion::HistoryKey;
use crate::passes::hiz::counters::Counter;
use crate::rays::shade::SHADE;
use crate::rays::Taken;
use crate::timing::GpuPass;
use crate::{RenderView, Renderer};

/// `place.wgsl`'s and `rays.wgsl`'s lanes a workgroup.
const LANES: u32 = 64;
/// `cs_ask`'s side.
const ASK: u32 = 8;

fn groups(step: Step, [across, down]: [u32; 2], slots: u32) -> [u32; 2] {
    match step {
        Step::Ask => [across.div_ceil(ASK), down.div_ceil(ASK)],
        Step::Settle | Step::Make => [(across * down).div_ceil(CHUNK), 1],
        Step::Age => [slots.div_ceil(LANES), 1],
        Step::Plan | Step::OrderSlots => [1, 1],
        Step::CountSlots | Step::Give => [slots.div_ceil(CHUNK), 1],
    }
}

impl Renderer {
    /// Before any pass records, once the frame's tree is taken; the screen's own view only, so a
    /// texture camera never holds a cache. Off, or with the tree refused, nothing is kept.
    pub(crate) fn begin_surface_cache(
        &mut self,
        view: &mut RenderView,
        wanted: bool,
        key: HistoryKey,
    ) {
        let targets = &mut view.post_fx.targets;
        if !wanted || !self.ray_shade.traces() {
            targets.remove::<SurfaceCache>();
            return;
        }
        let (device, passes) = (&self.device, &self.post_passes.surface_cache);
        let cache = targets.get_or(|| SurfaceCache::new(device, passes, key));
        if !cache.follows(key) {
            *cache = SurfaceCache::new(device, passes, key);
        }
        cache.due = true;
    }

    /// The base camera's, over the depth its opaque pass left.
    pub(crate) fn run_surface_cache(&mut self, view: &mut RenderView, ctx: &mut CameraCtx) {
        let size = view.scene_size();
        let size = (size.width, size.height);
        let cache = view.post_fx.targets.get_mut::<SurfaceCache>();
        let Some(cache) = cache.filter(|c| ctx.is_first && c.due) else {
            return;
        };
        cache.due = false;
        let Some((tree, shade)) = self.ray_groups() else {
            return;
        };
        let passes = &self.post_passes.surface_cache;
        cache.fit(&self.device, passes, &view.depth_view, size);
        cache.counter.collect(&self.device, Counter::first_word);
        cache.frame += 1;
        let eye = Eye {
            view_proj: ctx.view_proj,
            position: ctx.cam.position,
            forward: ctx.cam.forward(),
        };
        let uniform = CacheUniform::new(&eye, cache.origin, cache.frame, size);
        self.queue
            .counted_write_buffer(&cache.uniform, 0, bytemuck::bytes_of(&uniform));
        let sized = cache.sized.value().expect("fitted above");
        let encoder = ctx.commands.encoder();
        self.place_patches(encoder, (cache, sized), size);
        self.trace_patches(encoder, (cache, sized), (&tree, &shade));
        if draws(ctx.stack.view_mode) {
            self.draw_patches(encoder, (cache, sized), &view.post_fx.scene_hdr.view);
        }
        let counts = (&cache.counts, 0, 4);
        cache.counter.copy(&self.device, encoder, &[counts]);
        cache.counter.request(0, &mut ctx.commands);
        let counters = &mut self.frame_counters;
        counters.surface_cache_patches = cache.counter.drawn;
        counters.surface_cache_rays = u64::from(cache.counter.drawn) * u64::from(RAYS);
        counters.surface_cache_bytes = cache.bytes();
    }

    fn place_patches(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        (cache, sized): (&SurfaceCache, &Sized),
        size: (u32, u32),
    ) {
        encoder.counted_clear_buffer(&cache.claims, 0, None);
        encoder.counted_clear_buffer(&cache.counts, 0, None);
        let mut pass = encoder.counted_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("Surface Cache Place"),
            timestamp_writes: self.gpu_timer.compute_writes(GpuPass::SurfaceCache),
        });
        pass.set_bind_group(FRAME, &sized.frame, &[]);
        pass.set_bind_group(OWN, &sized.place, &[]);
        let steps = &self.post_passes.surface_cache.steps;
        for (step, pipeline) in Step::ALL.into_iter().zip(steps) {
            let [x, y] = groups(step, grid(size), cache.capacity);
            pass.set_pipeline(pipeline.get());
            pass.dispatch_workgroups(x, y, 1);
        }
    }

    fn trace_patches(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        (cache, sized): (&SurfaceCache, &Sized),
        (tree, shade): (&Taken, &wgpu::BindGroup),
    ) {
        let mut pass = encoder.counted_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("Surface Cache Rays"),
            timestamp_writes: self.gpu_timer.compute_writes(GpuPass::SurfaceCacheRays),
        });
        pass.set_pipeline(self.post_passes.surface_cache.rays.get(tree.path));
        pass.set_bind_group(FRAME, &sized.frame, &[]);
        pass.set_bind_group(OWN, &cache.light, &[]);
        pass.set_bind_group(SHADE, shade, &[]);
        pass.set_bind_group(crate::rays::GROUP, &tree.statics, &[]);
        pass.dispatch_workgroups(cache.capacity.div_ceil(LANES), 1, 1);
    }

    fn draw_patches(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        (cache, sized): (&SurfaceCache, &Sized),
        target: &wgpu::TextureView,
    ) {
        let mut pass = encoder.counted_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Surface Cache View"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: self.gpu_timer.writes(GpuPass::SurfaceCache),
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(self.post_passes.surface_cache.view.get());
        pass.set_bind_group(FRAME, &sized.frame, &[]);
        pass.set_bind_group(OWN, &cache.shown, &[]);
        pass.draw(0..3, 0..1);
    }
}
