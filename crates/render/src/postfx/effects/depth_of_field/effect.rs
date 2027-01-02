use super::super::{touches, History, Owner, Pass, PassCx, PostEffect};
use super::{DofParams, DofTargets};
use crate::gpu::commands::Commands;
use crate::postfx::params::Gate;
use crate::postfx::params::{effect_runs, PostSource};
use crate::postfx::PostFx;
use rusty_components::DofMode;
use rusty_core::settings::graphics_options::GraphicsOption;
use rusty_core::settings::GraphicsSettings;
use rusty_gpu::graph::FrameResource::{Effect, SceneColor, Velocity};

pub(crate) const EFFECT: PostEffect = PostEffect {
    name: "depth_of_field",
    owner: Owner::Volume,
    gate: Gate::option(GraphicsOption::DepthOfField),
    history: History::None("blurs this frame's colour by this frame's depth"),
    module: None,
    composite: &[],
    grade: &[],
    passes: &[Pass::Scene {
        order: 10,
        run: focus,
        // Its depths are the velocity target's.
        touches: touches(&[SceneColor, Velocity], &[], &[Effect("depth_of_field")]),
        redraws: Some(|slots| slots.get::<DofTargets>().map(|t| &t.focused)),
    }],
};

fn focus(pfx: &mut PostFx, cx: &PassCx, commands: &mut Commands) {
    let runs = cx.effect.full && !cx.editor;
    let (post, graphics) = (cx.effect.post, cx.effect.graphics);
    let params = dof_params(post, graphics, pfx.full_size.1).filter(|_| runs);
    let params = params.zip(cx.velocity);
    let passes = (&cx.passes.depth_of_field, cx.timer);
    pfx.run_depth_of_field(cx.gpu, commands.encoder(), passes, params);
}

fn dof_params(post: PostSource, graphics: GraphicsSettings, height: u32) -> Option<DofParams> {
    let dof = &post
        .volume
        .filter(|_| dof_enabled(post, graphics))?
        .depth_of_field;
    let levels = &graphics.quality.depth_of_field_resolution_divisor;
    let divisor = dof.quality.pick(levels, dof.resolution_divisor);
    DofParams::new(dof, height, divisor)
}

/// `motion::target_wanted` asks it too: the velocity target holds the depths it reads.
pub(crate) fn dof_enabled(post: PostSource, graphics: GraphicsSettings) -> bool {
    let on = post
        .volume
        .is_some_and(|vc| vc.depth_of_field.mode != DofMode::Off);
    effect_runs(graphics, EFFECT.gate, on)
}
