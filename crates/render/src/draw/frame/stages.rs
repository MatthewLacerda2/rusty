//! The stages [`super::FRAME_PASSES`] and [`super::CAPTURE_PASSES`] list, in their
//! order: each a thin call into the feature's own module.

use std::cell::Cell;

use super::FrameCtx;
use crate::draw::stack::StackPass;
use crate::lod::mesh_levels::CastLevels;
use crate::lod::LodSelection;
use crate::passes::particles::gpu::depth::collides;
use crate::postfx::effects::ssr::rays::transparent::refraction::{self, Glass};
use crate::postfx::effects::{ssr, surface_cache, taa};
use crate::postfx::params::borrow_post_source;
use crate::render_texture::keep_shown;
use crate::{build_camera_stack, RenderSwitch, RenderView, Renderer};
use rusty_core::settings::GraphicsSettings;
use rusty_scene::view_mode::ViewMode;

pub(super) fn assets(r: &mut Renderer, view: &mut RenderView, ctx: &mut FrameCtx) {
    r.lap("setup");
    r.open_notes(ctx.scene);
    let size = view.size();
    view.resize(&r.device, size.width, size.height);
    r.upload_scene_assets(ctx.scene);
    r.lap("assets");
    if !r.capture.static_only {
        r.proxy_volumes.begin_frame(ctx.scene);
    }
}

pub(super) fn reflection_probes(r: &mut Renderer, _: &mut RenderView, ctx: &mut FrameCtx) {
    // A realtime probe's capture shades with the cubes as the frame placed them: placing from the
    // probe would move slots, even the one being written.
    if ctx.capture && !r.capture.static_only {
        return;
    }
    r.follow_realtime_probes(ctx.scene);
    r.update_reflection_probes(ctx.scene, ctx.camera.position);
}

/// A capture never refreshes one: it is one, or a bake.
pub(super) fn realtime_probes(r: &mut Renderer, _: &mut RenderView, ctx: &mut FrameCtx) {
    if ctx.capture {
        return;
    }
    r.lap("prepare");
    r.refresh_realtime_probes(ctx.scene, ctx.camera.position);
    r.lap("realtime_probes");
}

pub(super) fn lightmaps(r: &mut Renderer, _: &mut RenderView, ctx: &mut FrameCtx) {
    let mut parts = r.switches.lightmap_lists(&ctx.scene.lightmaps);
    let live = parts.len();
    if r.switches.on(RenderSwitch::Lightmaps) {
        let pages = ctx.scene.lightmaps.pages.len() as u32;
        parts.extend(r.stand_ins.leaving_lightmaps(ctx.scene, pages));
    }
    let gpu = (&r.queue, &r.staging);
    if (r.lightmaps).bind_fading(&r.device, gpu, &parts, live) {
        r.global_bind_group_dirty = true;
    }
    r.note_scene_lightmaps(ctx.scene);
}

pub(super) fn fog_volume(r: &mut Renderer, _: &mut RenderView, _: &mut FrameCtx) {
    r.global_bind_group_dirty |= r.fog_volume.tick(&r.device);
}

pub(super) fn lighting(r: &mut Renderer, _: &mut RenderView, ctx: &mut FrameCtx) {
    r.upload_lighting(ctx.scene);
    r.note_unbaked(ctx.scene);
    r.lap("prepare");
}

pub(super) fn extract(r: &mut Renderer, _: &mut RenderView, ctx: &mut FrameCtx) {
    r.follow_stand_ins(ctx.scene, ctx.capture);
    r.extract_scene(ctx.scene);
    r.grass.sweep();
    r.lap("extract");
}

pub(super) fn sky_reflection(r: &mut Renderer, _: &mut RenderView, ctx: &mut FrameCtx) {
    if r.sky_fade.view().is_some() {
        return r.mix_fading_skies();
    }
    let gpu = (&r.device, &r.queue);
    let look = crate::gpu::uniforms::panorama(&ctx.scene.skybox);
    let panorama = r.skybox_texture.as_deref().map(|p| (p, look));
    let settings = crate::gpu::uniforms::ProceduralSkyUniform::from_settings(&ctx.scene.sky);
    let source = (panorama, &settings);
    let sky = r.sky_reflection.prepare(gpu, &r.gpu_timer, source);
    r.frame_counters.sky_reflection_bakes += u32::from(sky.baked);
    r.global_bind_group_dirty |= sky.rebind;
    r.spare_global_group.switched |= sky.switched;
}

pub(super) fn decals(r: &mut Renderer, _: &mut RenderView, ctx: &mut FrameCtx) {
    r.upload_decals(ctx.scene);
}

pub(super) fn particles(r: &mut Renderer, view: &mut RenderView, ctx: &mut FrameCtx) {
    if !ctx.capture {
        let rays = ctx.particle_rays.take();
        let at = (ctx.screen.base_id, rays.is_some());
        let depth = r.take_particle_depth(view, ctx.scene, at);
        r.step_gpu_particles(ctx.scene, depth, rays);
        r.follow_dissolves(ctx.scene);
    } else if !collides(ctx.scene) {
        // With no depth, it must not spend a colliding emitter's ticks.
        r.step_gpu_particles(ctx.scene, None, None);
    }
    r.lap("prepare");
}

pub(super) fn camera_stack(r: &mut Renderer, _: &mut RenderView, ctx: &mut FrameCtx) {
    let playing = !ctx.editor_mode;
    ctx.screen = build_camera_stack(&ctx.camera, ctx.scene, playing, &r.draw_poses);
    ctx.shadow_source = ctx.screen.base_id;
}

fn traced_glass(
    r: &Renderer,
    view: &RenderView,
    ctx: &FrameCtx,
    graphics: GraphicsSettings,
) -> Glass {
    let full = !ctx.capture && ctx.scene.view_mode(ctx.screen.base_id).shaded();
    let runs = refraction::divisor(graphics.quality.ray_traced_refraction, full).is_some();
    if !runs || view.has_forward_override() {
        return Glass::default();
    }
    let main = std::iter::once((&ctx.screen.cameras[0], view.aspect()));
    let textures = ctx.textures.iter().filter(|t| t.target.post_fx);
    let textures = textures.map(|t| {
        let (w, h) = (t.target.width.max(1), t.target.height.max(1));
        (&t.camera, w as f32 / h as f32)
    });
    r.traced_glass(ctx.scene, main.chain(textures))
}

pub(super) fn ray_tree(r: &mut Renderer, view: &mut RenderView, ctx: &mut FrameCtx) {
    let (scene, base) = (ctx.scene, ctx.screen.base_id);
    let guards = borrow_post_source(scene, base);
    let (post, graphics) = (guards.source(), r.graphics(ctx.editor_mode));
    let caches = surface_cache::wanted(post, graphics, scene.view_mode(base))
        .filter(|_| !view.has_forward_override());
    let mask = ctx.screen.cameras[0].culling_mask;
    let glass = traced_glass(r, view, ctx, graphics);
    let all = caches.is_some() || glass.in_view;
    let movers = (all || ssr::rays::hits_movers(post, graphics)).then_some(mask);
    let wanted = all || ssr::rays::traces(post, graphics, true);
    r.begin_ray_shade(scene, (wanted, glass.held), movers);
    ctx.particle_rays = r.take_particle_rays(scene);
    let eye = ctx.screen.cameras[0].position;
    r.begin_surface_cache(view, caches, (scene, base), (eye, mask));
    r.lap("setup");
}

/// Shadows follow the base camera, which every camera samples: its cascades, its LOD
/// levels and its small-object cull, so a shadow shows what its caster shows.
pub(super) fn shadows(r: &mut Renderer, view: &mut RenderView, ctx: &mut FrameCtx) {
    let guards = borrow_post_source(ctx.scene, ctx.shadow_source);
    let settings = guards.source().volume.map(|vc| vc.shadows);
    let settings = settings.unwrap_or_default();
    keep_shown(ctx.scene, &mut ctx.textures);
    ctx.open(r);
    let base = &ctx.screen.cameras[0];
    let kept = r.retained.scene_mut(ctx.scene.id());
    let groups = &mut kept.expect("`extract` ran").lod_groups;
    let lod = match ctx.capture {
        true => LodSelection::for_view(groups, base, ViewMode::SHADED, false),
        false => LodSelection::for_shadows(groups, base),
    };
    let commands = ctx.commands.as_mut().expect("opened above");
    let at = (base, view.aspect(), ctx.capture);
    let threshold = r.quality.mesh_lod_threshold;
    (r.shadow_renderer).follow_levels(threshold, r.capture.static_only);
    let levels = match ctx.capture {
        true => CastLevels::default(),
        false => view.cast_levels(ctx.scene.id(), (&ctx.screen, &ctx.textures), threshold),
    };
    r.run_shadow_passes(commands, ctx.scene, at, (&settings, &lod, levels));
    r.bind_shadow_maps();
    ctx.lod = Some(lod);
    if !ctx.capture {
        r.lap("shadows");
    }
}

pub(super) fn render_textures(r: &mut Renderer, view: &mut RenderView, ctx: &mut FrameCtx) {
    let commands = ctx.take();
    let commands = r.draw_render_textures(view, ctx.scene, &ctx.textures, commands);
    ctx.commands = Some(commands);
    r.lap("render_textures");
}

pub(super) fn ui(r: &mut Renderer, view: &mut RenderView, ctx: &mut FrameCtx) {
    let commands = ctx.commands.as_mut().expect("`shadows` opened it");
    let base = &ctx.screen.cameras[0];
    r.prepare_ui(commands, view, ctx.scene, base, ctx.editor_mode);
    r.lap("ui");
}

pub(super) fn cameras(r: &mut Renderer, view: &mut RenderView, ctx: &mut FrameCtx) {
    let guards = borrow_post_source(ctx.scene, ctx.screen.base_id);
    let post = guards.source();
    let graphics = r.graphics(ctx.editor_mode);
    let view_mode = ctx.scene.view_mode(ctx.screen.base_id);
    let full = crate::draw::stack::post_fx(true, view_mode);
    ctx.taa_on = taa::runs(view, post, graphics, full, ctx.editor_mode);
    ctx.scaled = view.scaled_output(&r.device, !taa::upscales(view, ctx.taa_on));
    let commands = ctx.take();
    let pass = StackPass {
        stack: &ctx.screen.cameras,
        entities: &ctx.screen.entities,
        base_id: ctx.screen.base_id,
        post,
        output: ctx.scaled.as_ref().or(ctx.output),
        editor_mode: ctx.editor_mode,
        full_post_fx: full,
        motion_frames: 1,
        view_mode,
        lod: Cell::new(ctx.lod.take()),
    };
    let commands = r.draw_stack(view, ctx.scene, (pass, commands));
    ctx.commands = Some(commands);
}

pub(super) fn screen(r: &mut Renderer, view: &mut RenderView, ctx: &mut FrameCtx) {
    let commands = ctx.take();
    let output = ctx.output.expect("a frame draws to an output");
    let outputs = (ctx.scaled.as_ref(), output);
    r.finish_screen(commands, view, outputs, ctx.editor_mode);
}

pub(super) fn finish(r: &mut Renderer, view: &mut RenderView, ctx: &mut FrameCtx) {
    r.end_ray_shade();
    let guards = borrow_post_source(ctx.scene, ctx.screen.base_id);
    let knob = guards.source().camera.map_or(0.0, |c| c.taa_mip_bias);
    let bias = taa::sample_bias(view, ctx.taa_on, knob);
    r.finish_main_frame(view, ctx.scene, (bias, ctx.editor_mode));
}

pub(super) fn capture_camera(r: &mut Renderer, view: &mut RenderView, ctx: &mut FrameCtx) {
    let commands = ctx.take();
    let pass = StackPass {
        stack: &ctx.screen.cameras,
        entities: &ctx.screen.entities,
        base_id: None,
        post: Default::default(),
        output: None,
        editor_mode: false,
        full_post_fx: false,
        motion_frames: 1,
        // Lights what it bakes, whatever any camera's mode.
        view_mode: Default::default(),
        lod: Cell::default(),
    };
    let commands = r.draw_stack(view, ctx.scene, (pass, commands));
    ctx.commands = Some(commands);
}

pub(super) fn counters(r: &mut Renderer, view: &mut RenderView, _: &mut FrameCtx) {
    r.finish_counters(view);
}
