use super::super::{touches, History, Owner, Pass, PassCx, PostEffect};
use super::TaaHistory;
use crate::gpu::commands::Commands;
use crate::postfx::params::Gate;
use crate::postfx::params::{effect_runs, PostSource};
use crate::postfx::PostFx;
use crate::RenderView;
use rusty_core::settings::graphics_options::GraphicsOption;
use rusty_core::settings::GraphicsSettings;
use rusty_gpu::frame::graph::FrameResource::{Effect, SceneColor, TaaReactive, Velocity};

pub(super) const ORDER: u16 = 15;

pub(crate) const EFFECT: PostEffect = PostEffect {
    name: "taa",
    owner: Owner::Camera,
    gate: Gate::option(GraphicsOption::Taa),
    history: History::Reads(|cx| cx.taa),
    module: None,
    composite: &[],
    grade: &[],
    passes: &[
        Pass::Scene {
            order: ORDER,
            run: resolve,
            // Its history is its last frame's output, which it then writes; it clears the
            // reactive mask after reading it.
            touches: touches(
                &[SceneColor, Effect("depth_of_field"), Velocity, TaaReactive],
                &[Effect("taa")],
                &[Effect("taa"), TaaReactive],
            ),
            redraws: Some(|slots| slots.get::<TaaHistory>().and_then(TaaHistory::output)),
        },
        super::sharpen::PASS,
    ],
};

fn resolve(pfx: &mut PostFx, cx: &PassCx, commands: &mut Commands) {
    let camera = cx.effect.post.camera;
    let tune = camera.map(super::params::TaaTune::from_camera);
    let passes = (super::TaaPasses::of(cx.passes), cx.timer);
    let tune = tune.unwrap_or_default();
    super::run(pfx, cx.gpu, commands.encoder(), passes, (tune, cx.velocity));
}

pub(crate) fn taa_enabled(post: PostSource, graphics: GraphicsSettings) -> bool {
    post.camera
        .is_some_and(|cam| effect_runs(graphics, EFFECT.gate, cam.taa_active))
}

pub(crate) fn wanted(
    post: PostSource,
    graphics: GraphicsSettings,
    full: bool,
    scene_view: bool,
) -> bool {
    full && !scene_view && taa_enabled(post, graphics)
}

/// The one predicate every caller asks (`draw_stack`, `Renderer::render`, the gizmos).
pub(crate) fn runs(
    view: &RenderView,
    post: PostSource,
    graphics: GraphicsSettings,
    full: bool,
    scene_view: bool,
) -> bool {
    wanted(post, graphics, full, scene_view) && !view.has_forward_override()
}
