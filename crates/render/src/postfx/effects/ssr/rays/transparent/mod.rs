//! *Mixed* for the translucents, as HDRP's transparent depth prepass: the nearest one's
//! surface at the rays' size and rays from it, bound as `t_ssr_rays`. [`refraction`] goes the same
//! way, with SSR or without, beside it in the same texture.

mod covered;
pub(crate) mod refraction;
mod targets;

pub(crate) use targets::TransparentRays;

use super::super::record::{begin, opaque_target, pipeline_layout};
use super::super::targets::SsrTargets;
use super::cached::{cached_group, remove_transparent_rays, CachedOf, RayPass};
use super::targets::{ray_size, RayTargets};
use crate::draw::batch::DrawBatch;
use crate::draw::camera::CameraCtx;
use crate::gpu::fullscreen::Fullscreen;
use crate::gpu::groups;
use crate::gpu::layout_entries::texture_entry;
use crate::gpu::ops::CountedEncoder as _;
use crate::gpu::pipelines::surface::SolidPass;
use crate::gpu::pipelines::LazyPipeline;
use crate::gpu::shaders::ShaderRegistry;
use crate::postfx::effects::surface_cache::hit_light;
use crate::postfx::HDR_FORMAT;
use crate::rays::{hardware, Taken};
use crate::scene::MaterialRecords;
use crate::timing::GpuPass;
use crate::{MaterialData, RenderView, Renderer};
use targets::{Lane, Shape};

/// The bound's one group.
const RAYS: u32 = 0;

pub(crate) struct TransparentRayPass {
    surface: wgpu::BindGroupLayout,
    ray: RayPass,
    bent: refraction::BentPass,
    bound: LazyPipeline,
}

impl TransparentRayPass {
    pub(super) fn new(
        device: &wgpu::Device,
        registry: &mut ShaderRegistry,
        (inputs, shade): (&wgpu::BindGroupLayout, &wgpu::BindGroupLayout),
    ) -> Self {
        let surface = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("SSR Transparent Surface Layout"),
            entries: &[texture_entry(0, wgpu::TextureViewDimension::D2)],
        });
        let file = "postfx/ssr_transparent.wgsl";
        let shader = hardware::load(device, registry, file);
        let ray = RayPass::new(device, (file, &shader), [inputs, &surface, shade], 1);
        let bent = refraction::BentPass::new(device, registry, (&surface, shade));
        let layout = pipeline_layout(device, &[&surface]);
        let shader = ("postfx/ssr_transparent_bound.wgsl", "fs_bound");
        let bound = fullscreen(device, registry, shader, layout);
        Self {
            surface,
            ray,
            bent,
            bound,
        }
    }

    pub(super) fn lazy_pipelines(&self) -> [&LazyPipeline; 5] {
        let [ray, cached] = self.ray.lazy_pipelines();
        let [bent, cached_bent] = self.bent.ray.lazy_pipelines();
        [ray, cached, bent, cached_bent, &self.bound]
    }
}

fn fullscreen(
    device: &wgpu::Device,
    registry: &mut ShaderRegistry,
    (path, entry): (&str, &'static str),
    layout: wgpu::PipelineLayout,
) -> LazyPipeline {
    let shader = registry.load(device, path, path);
    LazyPipeline::new(device, move |device| {
        Fullscreen {
            label: entry,
            shader: &shader,
            layout: &layout,
            vs: "vs_fullscreen",
            fs: entry,
        }
        .colour(device, &[Some(opaque_target(HDR_FORMAT))])
    })
}

/// A map, a detail or a decal may smooth it anywhere.
fn smoothest(m: &MaterialData) -> f32 {
    let mapped = m.use_roughness_map != 0 || m.detail.use_detail_map != 0;
    match mapped || m.receive_decals != 0 {
        true => 1.0,
        false => 1.0 - m.roughness.max(0.04),
    }
}

/// `receive_ssr` already leaves out one rougher than the march's floor.
pub(crate) fn tracing<'a>(
    translucents: &'a [DrawBatch],
    records: &MaterialRecords,
    threshold: f32,
) -> Vec<&'a DrawBatch> {
    let reaches = |b: &&DrawBatch| smoothest(records.table().get(b.key.record)) >= threshold;
    let receives = translucents.iter().filter(|b| b.key.traits.receive_ssr);
    receives.filter(reaches).collect()
}

struct Traced {
    covers: Option<[glam::Vec2; 2]>,
    divisor: u32,
    inputs: wgpu::BindGroup,
    shade: wgpu::BindGroup,
    tree: Taken,
    batches: Vec<DrawBatch>,
}

pub(crate) struct Asked {
    pub reflected: Option<([f32; 4], bool)>,
    pub bent: Option<u32>,
}

/// Texels.
#[derive(Default)]
pub(crate) struct Drawn {
    pub reflected: u64,
    pub bent: u64,
}

impl Renderer {
    /// Base camera only.
    pub(crate) fn trace_transparent_rays(
        &mut self,
        ctx: &mut CameraCtx,
        view: &mut RenderView,
        asked: Asked,
    ) -> Drawn {
        let translucents = ctx.solids.draws.transparent.as_slice();
        let reflected = self.transparent_ray_inputs(view, translucents, asked.reflected);
        let bent = self.bent_ray_inputs(ctx, asked.bent);
        if bent.is_none() {
            remove_transparent_rays(&mut view.post_fx, |g| &mut g.bent);
        }
        if reflected.is_none() {
            remove_transparent_rays(&mut view.post_fx, |g| &mut g.transparent);
        }
        if reflected.is_none() && bent.is_none() {
            view.post_fx.targets.remove::<TransparentRays>();
            return Drawn::default();
        }
        let size = |t: &Option<Traced>| {
            let divisor = t.as_ref().map(|t| t.divisor);
            divisor.map(|d| ray_size(view.post_fx.full_size, d))
        };
        let (shape, lanes) = Shape::of([size(&reflected), size(&bent)]);
        let t = self.fit_transparent_rays(view, shape);
        let mut drawn = Drawn::default();
        if let (Some(traced), Some(lane)) = (&reflected, lanes[0]) {
            let at = (&t, lane);
            let pass = GpuPass::SsrTransparentRays;
            let encoder = ctx.commands.encoder();
            self.draw_transparent_surface(encoder, view, at, (&traced.batches, pass));
            self.trace_lane(encoder, view, at, (traced, pass));
            drawn.reflected = lane.texels();
        }
        if let (Some(traced), Some(lane)) = (&bent, lanes[1]) {
            let reflected = reflected.as_ref().map_or(0, |t| t.divisor);
            let lane = lane.within(traced.covers);
            self.trace_bent(ctx, view, (&t, lane), (traced, reflected));
            drawn.bent = lane.texels();
        }
        self.bind_ssr_rays(view, &t.layers);
        drawn
    }

    fn trace_lane(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        view: &mut RenderView,
        (t, lane): (&TransparentRays, Lane),
        (traced, timed): (&Traced, GpuPass),
    ) {
        let passes = &self.post_passes.ssr.rays.transparent;
        let (which, rays): (CachedOf, _) = match timed {
            GpuPass::RefractionRays => (|g| &mut g.bent, &passes.bent.ray),
            _ => (|g| &mut g.transparent, &passes.ray),
        };
        let light = hit_light(view);
        let [surface, ray, bounded] = t.of(lane);
        let own = [surface];
        let cached = cached_group(&mut view.post_fx, (&self.device, rays, &own), light, which);
        let clear = wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT);
        let [surface, traced_ray] = t.groups(lane);
        {
            let timed = self.gpu_timer.writes(timed);
            let mut pass = begin(encoder, "Transparent Rays", &[(ray, clear)], timed);
            lane.set_viewport(&mut pass);
            let bound = [&traced.inputs, surface, &traced.shade];
            rays.draw(&mut pass, bound, cached.as_ref(), &traced.tree);
        }
        let timed = self.gpu_timer.writes(timed);
        let mut pass = begin(
            encoder,
            "Transparent Rays Bound",
            &[(bounded, clear)],
            timed,
        );
        lane.set_viewport(&mut pass);
        pass.set_pipeline(passes.bound.get());
        pass.set_bind_group(RAYS, traced_ray, &[]);
        pass.draw(0..3, 0..1);
    }

    /// `None` unless the opaque rays traced this frame and a translucent can take one.
    fn transparent_ray_inputs(
        &mut self,
        view: &RenderView,
        translucents: &[DrawBatch],
        rays: Option<([f32; 4], bool)>,
    ) -> Option<Traced> {
        let ([threshold, _, divisor, _], movers) = rays?;
        view.post_fx.targets.get::<RayTargets>()?;
        let targets = view.post_fx.targets.get::<SsrTargets>()?;
        let inputs = targets.frame_group()?.clone();
        let tracing = tracing(translucents, &self.retained.records, threshold);
        let batches: Vec<DrawBatch> = tracing.into_iter().cloned().collect();
        if batches.is_empty() {
            return None;
        }
        let (tree, shade) = self.ray_groups(movers)?;
        Some(Traced {
            covers: None,
            divisor: divisor as u32,
            inputs,
            shade,
            tree,
            batches,
        })
    }

    fn fit_transparent_rays(&self, view: &mut RenderView, shape: Shape) -> TransparentRays {
        let layout = &self.post_passes.ssr.rays.transparent.surface;
        let make = || TransparentRays::new(&self.device, layout, shape);
        let t = view.post_fx.targets.get_or(make);
        if t.shape != shape {
            *t = make();
        }
        t.clone()
    }

    /// Hidden by the opaque copy's eye distance: the view's depth is not at the rays' size.
    fn draw_transparent_surface(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        view: &RenderView,
        (t, lane): (&TransparentRays, Lane),
        (batches, timed): (&[DrawBatch], GpuPass),
    ) {
        let [surface, ..] = t.of(lane);
        let colour = [Some(wgpu::RenderPassColorAttachment {
            view: surface,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                store: wgpu::StoreOp::Store,
            },
        })];
        let mut pass = encoder.counted_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Transparent Rays Surface"),
            color_attachments: &colour,
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &t.depth,
                depth_ops: Some(wgpu::Operations {
                    load: crate::gpu::depth::CLEAR,
                    store: wgpu::StoreOp::Discard,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: self.gpu_timer.writes(timed),
            occlusion_query_set: None,
            multiview_mask: None,
        });
        lane.set_viewport(&mut pass);
        pass.set_bind_group(groups::GLOBAL, &self.global_bind_group, &[]);
        pass.set_bind_group(groups::SCENE, self.transparent_scene_group(view), &[]);
        let pipelines = SolidPass::SsrSurface(&self.transparent_pipelines);
        self.draw_batches(&mut pass, batches, pipelines);
    }
}
