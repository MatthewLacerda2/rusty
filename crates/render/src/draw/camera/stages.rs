//! The stages [`super::CAMERA_PASSES`] lists, in
//! its order: each a thin call into the feature's own module.

use super::buffer::Slot;
use super::CameraCtx;
use crate::draw::pass::{PassClear, ScenePassFrame};
use crate::motion::glass::StackCamera;
use crate::motion::still::steady_eye;
use crate::passes::ssao::SsaoFrame;
use crate::passes::wireframe::Turn;
use crate::postfx::effects::ssr;
use crate::postfx::effects::ssr::rays::transparent::{refraction, Asked};
use crate::postfx::effects::taa;
use crate::postfx::effects::taa::jitter::jittered;
use crate::{RenderView, Renderer};
use rusty_scene::view_mode::ViewMode;
use rusty_scene::ClearFlags;

pub(super) fn upload_camera(r: &mut Renderer, _: &mut RenderView, ctx: &mut CameraCtx) {
    r.camera_buffer.upload(&r.queue, &ctx.uniform);
}

pub(super) fn bin_clusters(r: &mut Renderer, _: &mut RenderView, ctx: &mut CameraCtx) {
    r.bin_clusters(&ctx.clusters, !ctx.overlay);
}

pub(super) fn volumetric_fog(r: &mut Renderer, view: &mut RenderView, ctx: &mut CameraCtx) {
    r.run_volumetric_fog(view, ctx);
}

pub(super) fn batch_solids(r: &mut Renderer, view: &mut RenderView, ctx: &mut CameraCtx) {
    let outline = ctx.stack.editor_mode;
    r.plan_cull(view, ctx);
    let order = r.opaque_order(view);
    let mut picks = view.pick_levels(ctx, r.quality.mesh_lod_threshold);
    let taa = taa::reactive_view(&view.post_fx).is_some();
    let motion = &mut view.motion;
    let last = glam::Mat4::from_cols_array(&ctx.uniform.prev_view_proj);
    let [_, _, x, y] = ctx.uniform.stack;
    motion.history.still.see_from(StackCamera {
        eye: taa.then(|| steady_eye(ctx.view_proj, last)).flatten(),
        fixed: ctx.view_proj == jittered(last, glam::vec2(x, y)),
        traces: ctx.traces,
        overlay: ctx.overlay,
    });
    let history = motion.active().then_some(&mut motion.history);
    let (scene, cam) = (ctx.scene, ctx.cam);
    if ctx.stack.output.is_some() {
        r.stand_ins.fade_objects(scene.id(), cam, &mut ctx.lod);
    }
    let culled = (&ctx.frustum, &ctx.lod, &mut picks);
    ctx.solids = r.precreate_solid_resources(scene, cam, culled, (outline, history, order));
    view.mesh_levels.keep(picks);
}

pub(super) fn occlusion(r: &mut Renderer, view: &mut RenderView, ctx: &mut CameraCtx) {
    r.cull_by_hiz(view, ctx);
    r.cull_grass(view, ctx);
}

const OPEN_CLEAR: PassClear = PassClear {
    color: Some(wgpu::Color::BLACK),
    flags: ClearFlags::SolidColor,
};

pub(super) fn scene_pass(r: &mut Renderer, view: &mut RenderView, ctx: &mut CameraCtx) {
    let frame = ScenePassFrame {
        clear: match ctx.stack.view_mode {
            // The lines are all `"Wireframe"` shows: no sky, no background colour.
            ViewMode::WIREFRAME if !ctx.overlay => OPEN_CLEAR,
            _ => PassClear::for_pass(ctx.is_first, ctx.cam.clear_flags, ctx.cam.background_color),
        },
        ssao: ctx
            .ssao
            .map(|plan| SsaoFrame::for_camera(plan, ctx.view_proj, ctx.cam)),
        base: ctx.is_first,
        ssil: ctx.ssil,
        surface_cache: ctx.surface_cache,
        screen_space: ctx.screen_space(),
        culled: ctx.solids.culled.clone(),
        floored: ctx.solids.floored,
        stand_ins: r.drawn_stand_ins(
            ctx.scene,
            (ctx.cam, &ctx.frustum),
            (view.has_forward_override(), ctx.stack.output.is_some()),
        ),
    };
    let encoder = ctx.commands.encoder();
    let scene = r.execute_scene_pass(encoder, view, &frame, &ctx.solids.draws.opaque);
    ctx.scene_pass = Some((frame, scene));
}

pub(super) fn particle_depth(r: &mut Renderer, view: &mut RenderView, ctx: &mut CameraCtx) {
    if ctx.is_first && ctx.stack.output.is_some() {
        r.keep_particle_depth(view, ctx);
    }
}

pub(super) fn debris(r: &mut Renderer, view: &mut RenderView, ctx: &mut CameraCtx) {
    r.draw_debris(view, ctx);
}

pub(super) fn ssil_source(r: &mut Renderer, view: &mut RenderView, ctx: &mut CameraCtx) {
    r.keep_ssil_source(view, ctx);
    // Only the opaque pass reads the bounce and the cache, and writes SSIL's share in alpha.
    if ctx.uniform.ssil != [0.0; 4] {
        ctx.uniform.ssil = [0.0; 4];
        let at = (&r.queue, ctx.commands.encoder());
        (r.camera_buffer).record(at, Slot::IndirectCleared, &ctx.uniform);
    }
}

pub(super) fn dissolve_births(r: &mut Renderer, view: &mut RenderView, ctx: &mut CameraCtx) {
    r.spawn_dust(view, ctx);
}

pub(super) fn surface_cache(r: &mut Renderer, view: &mut RenderView, ctx: &mut CameraCtx) {
    r.finish_surface_cache(view, ctx);
}

pub(super) fn ssr(r: &mut Renderer, view: &mut RenderView, ctx: &mut CameraCtx) {
    if ctx.is_first {
        let stack = ctx.stack;
        let settings = (
            stack.post,
            r.graphics(stack.editor_mode),
            stack.full_post_fx,
        );
        let at = (ctx.view_proj, ctx.cam.position, ctx.fog);
        let rays = r.ray_groups(ssr::rays::hits_movers(stack.post, settings.1));
        let texels = ssr::run((r, &mut ctx.commands), view, settings, at, rays);
        r.frame_counters.ssr_ray_texels += texels;
    }
}

pub(super) fn opaque_copy(r: &mut Renderer, view: &mut RenderView, ctx: &mut CameraCtx) {
    let encoder = ctx.commands.encoder();
    r.copy_opaque(encoder, view, &ctx.solids.draws.transparent, ctx.traces);
}

pub(super) fn transparent_rays(r: &mut Renderer, view: &mut RenderView, ctx: &mut CameraCtx) {
    if ctx.is_first {
        let stack = ctx.stack;
        let full = stack.full_post_fx;
        let graphics = r.graphics(stack.editor_mode);
        let movers = ssr::rays::hits_movers(stack.post, graphics);
        let rays = ssr::ray_frame(stack.post, graphics, full).map(|rays| (rays, movers));
        let bent = refraction::divisor(graphics.quality.ray_traced_refraction, full);
        let asked = Asked {
            reflected: rays,
            bent: bent.filter(|_| !view.has_forward_override()),
        };
        let drawn = r.trace_transparent_rays(ctx, view, asked);
        r.frame_counters.ssr_ray_texels += drawn.reflected;
        r.frame_counters.refraction_ray_texels += drawn.bent;
    }
}

pub(super) fn transparent(r: &mut Renderer, view: &mut RenderView, ctx: &mut CameraCtx) {
    r.draw_transparent(ctx.commands.encoder(), view, &ctx.solids.draws.transparent);
    crate::passes::transparent::opaque_copy::drop_group(view);
}

pub(super) fn depth_postpass(r: &mut Renderer, view: &mut RenderView, ctx: &mut CameraCtx) {
    let encoder = ctx.commands.encoder();
    r.draw_depth_postpass(encoder, view, &ctx.solids.draws.transparent);
}

pub(super) fn world_ui(r: &mut Renderer, view: &mut RenderView, ctx: &mut CameraCtx) {
    let encoder = ctx.commands.encoder();
    let before = view.ui.last_drawn();
    r.draw_world_ui(encoder, view, ctx.cam, ctx.view_proj, ctx.fog);
    // A canvas says nothing of what changed on it.
    let drew = view.ui.last_drawn() > before;
    view.motion.history.still.stir(drew);
}

pub(super) fn effects(r: &mut Renderer, view: &mut RenderView, ctx: &mut CameraCtx) {
    let camera = (ctx.cam, ctx.uniform.stack[0]);
    let encoder = ctx.commands.encoder();
    ctx.effects = r.draw_effects(encoder, view, ctx.scene, camera, ctx.view_proj);
    let drew = ctx.effects.draw_calls > 0;
    view.motion.history.still.stir(drew);
}

pub(super) fn count(r: &mut Renderer, _: &mut RenderView, ctx: &mut CameraCtx) {
    r.count_camera(&ctx.solids, ctx.effects);
}

pub(super) fn post_fx(r: &mut Renderer, view: &mut RenderView, ctx: &mut CameraCtx) {
    if ctx.is_last {
        r.run_post_fx(view, ctx);
    }
}

pub(super) fn wireframe(r: &mut Renderer, view: &mut RenderView, ctx: &mut CameraCtx) {
    let mode = ctx.stack.view_mode;
    let output = ctx.stack.output.filter(|_| mode.lines());
    if let Some(output) = output {
        let turn = Turn {
            last: ctx.is_last,
            overlay: ctx.overlay,
        };
        let encoder = ctx.commands.encoder();
        r.draw_wireframe(encoder, view, &ctx.solids, (mode, output), turn);
    } else if ctx.is_last {
        // Out of the mode: the ID and depth targets (8 bytes and 4 per pixel) go this frame.
        view.wireframe = None;
    }
}

pub(super) fn outline(r: &mut Renderer, view: &mut RenderView, ctx: &mut CameraCtx) {
    if let Some(output) = ctx.stack.output.filter(|_| ctx.is_last) {
        let encoder = ctx.commands.encoder();
        r.draw_outline(encoder, view, &ctx.solids, ctx.view_proj, output);
    }
}

pub(super) fn gizmo_depth(r: &mut Renderer, view: &mut RenderView, ctx: &mut CameraCtx) {
    if !ctx.is_first {
        return;
    }
    if !game_gizmos(view, ctx) || r.gizmos_upscaled(view, ctx) {
        view.gizmo_depth = None;
    } else if !ctx.is_last {
        r.keep_gizmo_depth(view, ctx);
    }
}

fn game_gizmos(view: &RenderView, ctx: &CameraCtx) -> bool {
    view.game_gizmos && !ctx.stack.editor_mode
}

pub(super) fn handles(r: &mut Renderer, view: &mut RenderView, ctx: &mut CameraCtx) {
    let Some(output) = ctx.stack.output.filter(|_| ctx.is_last) else {
        return;
    };
    if ctx.stack.editor_mode {
        let encoder = ctx.commands.encoder();
        r.draw_handles(encoder, view, ctx.scene, output, ctx.cam.position);
    } else if game_gizmos(view, ctx) {
        r.draw_game_gizmos(view, ctx, output);
    }
}

pub(super) fn overdraw(r: &mut Renderer, view: &mut RenderView, ctx: &mut CameraCtx) {
    let (mode, first) = (ctx.stack.view_mode, ctx.is_first);
    let prepass = ctx.screen_space() || ctx.solids.culled.is_some() || ctx.solids.floored;
    let encoder = ctx.commands.encoder();
    r.count_overdraw(encoder, view, (mode, first, prepass), &ctx.solids);
}

pub(super) fn overdraw_ramp(r: &mut Renderer, view: &mut RenderView, ctx: &mut CameraCtx) {
    if ctx.is_last && crate::passes::overdraw::drawn_by(ctx.stack.view_mode) {
        r.draw_overdraw_ramp(ctx.commands.encoder(), view);
    }
}
