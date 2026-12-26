use super::level::Grid;
use super::passes::{Step, FRAME, OWN};
use super::targets::{chunks, Sized, SurfaceCache, CHUNK};
use super::uniform::{grid, CacheUniform, Eye};
use super::{draws, lamps, Plan};
use crate::draw::camera::CameraCtx;
use crate::gpu::ops::{CountedEncoder as _, CountedQueue as _};
use crate::motion::HistoryKey;
use crate::passes::hiz::counters::Read;
use crate::rays::shade::SHADE;
use crate::rays::Taken;
use crate::timing::GpuPass;
use crate::{RenderSwitch, RenderView, Renderer};
use glam::Vec3;
use rusty_scene::Scene;

/// `place.wgsl`'s and `rays.wgsl`'s lanes a workgroup.
const LANES: u32 = 64;
/// `cs_ask`'s side.
const ASK: u32 = 8;

fn groups(step: Step, [across, down]: [u32; 2], slots: u32) -> [u32; 2] {
    match step {
        Step::Ask => [across.div_ceil(ASK), down.div_ceil(ASK)],
        Step::Settle | Step::Make => [chunks(across * down, slots), 1],
        Step::Land | Step::Age => [slots.div_ceil(LANES), 1],
        Step::Plan | Step::OrderSlots => [1, 1],
        Step::CountSlots | Step::Give => [slots.div_ceil(CHUNK), 1],
    }
}

impl Renderer {
    /// Before any pass records, once the frame's tree is taken; the screen's own view only, so a
    /// texture camera never holds a cache. Off, or with the tree refused, nothing is kept.
    /// `movers`: the mask that tree holds the moving on.
    pub(crate) fn begin_surface_cache(
        &mut self,
        view: &mut RenderView,
        wanted: Option<Plan>,
        (scene, base): (&Scene, Option<u32>),
        (eye, movers): (Vec3, u32),
    ) {
        let key = HistoryKey::new(scene, base);
        let targets = &mut view.post_fx.targets;
        let Some(plan) = wanted.filter(|_| self.ray_shade.traces()) else {
            targets.remove::<SurfaceCache>();
            return;
        };
        let (device, passes) = (&self.device, &self.post_passes.surface_cache);
        let grid = Grid::of(&plan.quality);
        let cache = targets.get_or(|| SurfaceCache::new(device, passes, (key, grid)));
        if !cache.follows(key) {
            *cache = SurfaceCache::new(device, passes, (key, grid));
        }
        cache.turn_to(device, passes, grid);
        (cache.due, cache.lit) = (Some(plan), false);
        let lamps = lamps::of(scene, self.clusters.staged());
        let mut lamps = (self.switches)
            .listed(RenderSwitch::ClusteredLights, &lamps)
            .to_vec();
        if let Some(drawn) = self.retained.scene(scene.id()) {
            lamps.extend(lamps::glows(scene, (drawn, &self.retained.records), movers));
        }
        let gpu = (device, &self.queue);
        if let Some(next) = &mut cache.next {
            next.lamps.refresh(gpu, &lamps, eye);
        }
        cache.lamps.refresh(gpu, &lamps, eye);
    }

    /// The base camera's, over the depth its prepass left: its opaque pass reads
    /// [`SurfaceCache::read`].
    pub(crate) fn record_surface_cache(
        &mut self,
        view: &mut RenderView,
        encoder: &mut wgpu::CommandEncoder,
        eye: &Eye,
    ) {
        let size = view.scene_size();
        let size = (size.width, size.height);
        let cache = view.post_fx.targets.get_mut::<SurfaceCache>();
        let Some((cache, plan)) = cache.and_then(|c| c.due.take().map(|plan| (c, plan))) else {
            return;
        };
        let Some(rays) = self.ray_groups(true) else {
            return;
        };
        cache.lit = true;
        let (rays, at) = ((&rays.0, &rays.1), (&view.depth_view, size, plan));
        if let Some(next) = &mut cache.next {
            self.feed(encoder, next, eye, at, rays);
        }
        self.feed(encoder, cache, eye, at, rays);
        let sized = cache.sized.value().expect("fitted as it was fed");
        let screen = &self.post_passes.surface_cache.screen;
        let groups = [&sized.frame, &cache.shown];
        (sized.screen).record(encoder, screen, groups, &self.gpu_timer);
    }

    /// A frame of patches placed and rays traced.
    fn feed(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        cache: &mut SurfaceCache,
        eye: &Eye,
        (depth, size, plan): (&wgpu::TextureView, (u32, u32), Plan),
        rays: (&Taken, &wgpu::BindGroup),
    ) {
        let passes = &self.post_passes.surface_cache;
        cache.fit(&self.device, passes, depth, (size, plan));
        cache.frame += 1;
        let stamp = (cache.frame, plan, cache.grid);
        let uniform = CacheUniform::new(eye, cache.origin, stamp, size);
        self.queue
            .counted_write_buffer(&cache.uniform, 0, bytemuck::bytes_of(&uniform));
        let light = cache.light(&self.device, passes).clone();
        let sized = cache.sized.value().expect("fitted above");
        self.place_patches(encoder, (cache, sized), size);
        let (now, before) = (&cache.patches, &cache.before);
        encoder.counted_copy_buffer_to_buffer((now, 0), (before, 0), now.size());
        self.trace_patches(encoder, (cache.capacity, sized), &light, rays);
    }

    /// Once the base camera's opaque pass has read it: the view mode's picture, and the counts.
    pub(crate) fn finish_surface_cache(&mut self, view: &mut RenderView, ctx: &mut CameraCtx) {
        let cache = view.post_fx.targets.get_mut::<SurfaceCache>();
        let Some(cache) = cache.filter(|c| ctx.is_first && c.lit) else {
            return;
        };
        cache.lit = false;
        cache.counter.collect(&self.device, |words| Read {
            drawn: words[0],
            late: words[1],
            ..Read::default()
        });
        let sized = cache.sized.value().expect("fitted before the opaque pass");
        let encoder = ctx.commands.encoder();
        if draws(ctx.stack.view_mode) {
            self.draw_patches(encoder, (cache, sized), &view.post_fx.scene_hdr.view);
        }
        let counts = (&cache.counts, 0, 8);
        cache.counter.copy(&self.device, encoder, &[counts]);
        cache.counter.request(0, &mut ctx.commands);
        let counters = &mut self.frame_counters;
        counters.surface_cache_patches = cache.counter.drawn;
        counters.surface_cache_rays = cache.counter.late.into();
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
        (capacity, sized): (u32, &Sized),
        light: &wgpu::BindGroup,
        (tree, shade): (&Taken, &wgpu::BindGroup),
    ) {
        let mut pass = encoder.counted_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("Surface Cache Rays"),
            timestamp_writes: self.gpu_timer.compute_writes(GpuPass::SurfaceCacheRays),
        });
        pass.set_pipeline(self.post_passes.surface_cache.rays.get(tree.path));
        pass.set_bind_group(FRAME, &sized.frame, &[]);
        pass.set_bind_group(OWN, light, &[]);
        pass.set_bind_group(SHADE, shade, &[]);
        pass.set_bind_group(crate::rays::GROUP, &tree.group, &[]);
        pass.dispatch_workgroups(capacity.div_ceil(LANES), 1, 1);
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
