use super::super::{touches, Composite, EffectCx, History, Owner, Pass, PassCx, Phase, PostEffect};
use super::ExposureParams;
use crate::gpu::commands::Commands;
use crate::postfx::params::Gate;
use crate::postfx::params::PostSource;
use crate::postfx::reads::SCENE_COLOR;
use crate::postfx::PostFx;
use rusty_components::{AutoExposure, ExposureMode};
use rusty_gpu::graph::FrameResource::Effect;

pub(crate) const EFFECT: PostEffect = PostEffect {
    name: "exposure",
    owner: Owner::Volume,
    // The player has no option for it: the exposure is the developer's look.
    gate: Gate::NONE,
    history: History::None(
        "it adapts on game time, which a redraw with no sim step does not advance",
    ),
    module: Some("postfx/effects/exposure.wgsl"),
    composite: &[Composite {
        phase: Phase::Hdr,
        order: 40,
        function: "hdr",
        slots: 1,
        textures: &[],
        reads: &[Effect("exposure")],
        pack,
    }],
    grade: &[],
    passes: &[Pass::Scene {
        order: 30,
        run: meter,
        // The adapted EV of the frame before, which it eases from.
        touches: touches(SCENE_COLOR, &[Effect("exposure")], &[Effect("exposure")]),
        redraws: None,
    }],
};

/// x: the fixed EV, y: `1` in Automatic (the composite reads the adapted EV).
fn pack(cx: &EffectCx, slots: &mut [[f32; 4]]) {
    let Some(vc) = cx.volume() else { return };
    let auto = vc.exposure.mode == ExposureMode::Automatic;
    slots[0] = [vc.exposure.fixed_ev, if auto { 1.0 } else { 0.0 }, 0.0, 0.0];
}

fn automatic<'a>(post: PostSource<'a>) -> Option<&'a AutoExposure> {
    post.volume
        .filter(|vc| vc.exposure.mode == ExposureMode::Automatic)
        .map(|vc| &vc.exposure.automatic)
}

fn meter(pfx: &mut PostFx, cx: &PassCx, commands: &mut Commands) {
    let (meter, scene) = pfx.exposure_and_scene();
    let Some(ae) = automatic(cx.effect.post).filter(|_| cx.effect.full) else {
        return meter.cut();
    };
    let step = meter.step(cx.key, cx.editor, cx.time);
    let params = ExposureParams::new(ae, step);
    let passes = (&cx.passes.exposure, cx.timer);
    meter.run(cx.gpu, commands, passes, scene, &params);
}
