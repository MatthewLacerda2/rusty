use crate::gpu::ops::CountedEncoder as _;
use crate::postfx::params::Gate;
use std::collections::BTreeMap;

use super::super::{touches, EffectCx, Gpu, History, LdrRun, Owner, Pass, PostEffect};
use super::CustomChain;
use crate::draw::graph::FrameResource::{Effect, Environment, Ldr, SceneDepth};
use crate::postfx::{PostFx, PostFxContext};
use crate::timing::GpuPass;

pub(crate) const EFFECT: PostEffect = PostEffect {
    name: "custom_effects",
    owner: Owner::Volume,
    gate: Gate::NONE,
    history: History::Reads(|cx| reads_history(&cx.effect)),
    module: None,
    composite: &[],
    grade: &[],
    passes: &[Pass::Ldr {
        order: 10,
        // Each authored effect may read depth and the sky; the history is the chain's
        // last frame, which it then copies.
        touches: touches(
            &[Ldr, SceneDepth, Environment],
            &[Effect("custom_effects")],
            &[Ldr, Effect("custom_effects")],
        ),
        prepare,
        run: LdrRun::InPlace(run),
    }],
};

static NO_PARAMS: BTreeMap<String, Vec<f32>> = BTreeMap::new();

fn chain<'a>(cx: &EffectCx<'a>) -> (&'a [String], &'a BTreeMap<String, Vec<f32>>) {
    match cx.volume() {
        Some(vc) => (&vc.custom_effects.names, &vc.custom_effects.params),
        None => (&[], &NO_PARAMS),
    }
}

fn reads_history(cx: &EffectCx) -> bool {
    !chain(cx).0.is_empty()
}

fn prepare(pfx: &mut PostFx, device: &wgpu::Device, cx: &EffectCx) -> bool {
    let (names, _) = chain(cx);
    pfx.custom.prepare(device, names, pfx.chain_size)
}

fn run(
    pfx: &mut PostFx,
    (device, queue): Gpu,
    encoder: &mut wgpu::CommandEncoder,
    ctx: &PostFxContext,
    cx: &EffectCx,
) {
    let (names, params) = chain(cx);
    let effects = pfx.custom.loaded(names);
    CustomChain::write_params(queue, &effects, params);
    let targets = pfx.custom.targets.as_ref().expect("`prepare` made them");
    let (mut src, mut dst) = (&pfx.ldr, &targets.ldr_b);
    for effect in &effects {
        let bg = pfx.io_bind_group(
            device,
            &src.view,
            &targets.history.view,
            ctx.depth_view,
            ctx.skybox,
        );
        let pass = (&effect.pipeline, ctx.timer.writes(GpuPass::PostFx));
        PostFx::fullscreen(encoder, pass, &[&bg, &effect.params], &dst.view);
        (src, dst) = (dst, src);
    }
    encoder.counted_copy_texture_to_texture(
        src.texture.as_image_copy(),
        targets.history.texture.as_image_copy(),
        src.texture.size(),
    );
    if let (1, Some(targets)) = (effects.len() % 2, &mut pfx.custom.targets) {
        std::mem::swap(&mut pfx.ldr, &mut targets.ldr_b);
    }
}
