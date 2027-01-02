use super::super::{touches, History, Owner, Pass, PassCx, PostEffect};
use super::{BlurParams, BlurTargets};
use crate::gpu::commands::Commands;
use crate::postfx::params::Gate;
use crate::postfx::params::{effect_runs, PostSource};
use crate::postfx::PostFx;
use rusty_core::settings::graphics_options::GraphicsOption;
use rusty_core::settings::GraphicsSettings;
use rusty_gpu::graph::FrameResource::{Effect, SceneColor, Velocity};

/// After TAA's: it blurs what the resolve left.
pub(super) const ORDER: u16 = 20;

pub(crate) const EFFECT: PostEffect = PostEffect {
    name: "motion_blur",
    owner: Owner::Camera,
    gate: Gate::option(GraphicsOption::MotionBlur),
    history: History::None(
        "its velocities are the motion vectors, counted where they are recorded",
    ),
    module: None,
    composite: &[],
    grade: &[],
    passes: &[Pass::Scene {
        order: ORDER,
        run: blur,
        touches: touches(
            &[
                SceneColor,
                Effect("depth_of_field"),
                Effect("taa"),
                Velocity,
            ],
            &[],
            &[Effect("motion_blur")],
        ),
        redraws: Some(|slots| slots.get::<BlurTargets>().map(|t| &t.blurred)),
    }],
};

fn blur(pfx: &mut PostFx, cx: &PassCx, commands: &mut Commands) {
    let (post, graphics) = (cx.effect.post, cx.effect.graphics);
    let blurs = wanted(post, graphics, cx.effect.full, cx.editor);
    let blur = blur_params(post, graphics, pfx.chain_size.1)
        .filter(|_| blurs)
        .map(|b| b.per_frames(cx.motion_frames));
    let passes = (&cx.passes.motion_blur, cx.timer);
    pfx.run_motion_blur(cx.gpu, commands.encoder(), passes, blur.zip(cx.velocity));
}

/// The Scene view never blurs, nor a view that wrote velocity only for depth of field.
pub(crate) fn wanted(
    post: PostSource,
    graphics: GraphicsSettings,
    full: bool,
    scene_view: bool,
) -> bool {
    full && !scene_view && motion_blur_enabled(post, graphics)
}

pub(crate) fn blur_params(
    post: PostSource,
    graphics: GraphicsSettings,
    height: u32,
) -> Option<BlurParams> {
    let cam = post
        .camera
        .filter(|_| motion_blur_enabled(post, graphics))?;
    let samples = cam.motion_blur_quality.pick(
        &graphics.quality.motion_blur_samples,
        cam.motion_blur_samples,
    );
    Some(BlurParams::new(cam, samples, height))
}

pub(crate) fn motion_blur_enabled(post: PostSource, graphics: GraphicsSettings) -> bool {
    post.camera
        .is_some_and(|cam| effect_runs(graphics, EFFECT.gate, cam.motion_blur_active))
}
