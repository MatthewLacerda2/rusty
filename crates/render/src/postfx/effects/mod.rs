use crate::gpu::commands::Commands;
use crate::postfx::params::Gate;
use rusty_gpu::graph::FrameResource;
use std::sync::LazyLock;

pub(crate) mod assemble;
mod context;
pub(crate) mod declared;
mod list;
mod passes;
mod slots;
pub(crate) mod textures;

// sorted: one module per effect (or family of effects); none reads another
pub(crate) mod bloom;
pub(crate) mod custom_effects;
pub(crate) mod depth_of_field;
pub(crate) mod exposure;
pub(crate) mod fxaa;
pub(crate) mod grading;
pub(crate) mod lens;
pub(crate) mod lens_flare;
pub(crate) mod motion_blur;
pub(crate) mod ssil;
pub(crate) mod ssr;
pub(crate) mod surface_cache;
pub(crate) mod taa;
pub(crate) mod volumetric_fog;

pub(crate) use context::{EffectCx, Gpu, GradeCx, HistoryCx, PassCx};
pub use list::Effects;
pub(crate) use passes::{OwnPasses, Passes};
pub(crate) use slots::Slots;
pub(crate) use textures::CompositeTexture;

use grading::{color_adjustments, color_lookup, lift_gamma_gain, tonemapping, white_balance};
use lens::{chromatic_aberration, film_grain, vignette};

pub(crate) static OWN_EFFECTS: &[PostEffect] = &[
    // sorted: one row per effect; stages and orders place them, not this list
    bloom::EFFECT,
    chromatic_aberration::EFFECT,
    color_adjustments::EFFECT,
    color_lookup::EFFECT,
    custom_effects::EFFECT,
    depth_of_field::EFFECT,
    exposure::EFFECT,
    film_grain::EFFECT,
    fxaa::EFFECT,
    lens_flare::EFFECT,
    lift_gamma_gain::EFFECT,
    motion_blur::EFFECT,
    tonemapping::EFFECT,
    vignette::EFFECT,
    white_balance::EFFECT,
];

pub(crate) static CORE_EFFECTS: &[PostEffect] = &[
    // sorted: one row per effect drawn with the renderer itself
    ssil::EFFECT,
    ssr::EFFECT,
    surface_cache::EFFECT,
    taa::EFFECT,
    volumetric_fog::EFFECT,
];

pub fn all() -> &'static Effects {
    static ALL: LazyLock<Effects> = LazyLock::new(|| Effects::with(CORE_EFFECTS));
    &ALL
}

pub(crate) struct PostEffect {
    pub name: &'static str,
    pub owner: Owner,
    pub gate: Gate,
    pub history: History,
    pub module: Option<&'static str>,
    pub composite: &'static [Composite],
    pub grade: &'static [Grade],
    pub passes: &'static [Pass],
}

#[derive(Clone, Copy)]
pub(crate) enum History {
    None(&'static str),
    /// Whether it runs on this frame of the view.
    Reads(fn(&HistoryCx) -> bool),
}

/// Public as a test hook: the completeness gate's layers name it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Owner {
    Volume,
    Camera,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Phase {
    Hdr,
    Display,
}

pub(crate) struct Composite {
    pub phase: Phase,
    pub order: u16,
    pub function: &'static str,
    pub slots: usize,
    pub textures: &'static [CompositeTexture],
    /// Its passes' targets.
    pub reads: &'static [FrameResource],
    pub pack: fn(&EffectCx, &mut [[f32; 4]]),
}

pub(crate) struct Grade {
    pub order: u16,
    pub function: &'static str,
    pub slots: usize,
    pub pack: fn(&GradeCx, &mut [[f32; 4]]),
}

pub(crate) enum Pass {
    /// Over the HDR scene, before the composite.
    Scene {
        order: u16,
        run: ScenePass,
        touches: Touches,
        /// Where it redraws the scene: what later passes read (`PostFx::scene_before`).
        redraws: Option<Redraw>,
    },
    Ldr {
        order: u16,
        touches: Touches,
        /// Readies this frame (compile, upload) and says whether the pass runs.
        prepare: fn(&mut super::PostFx, &wgpu::Device, &EffectCx) -> bool,
        run: LdrRun,
    },
}

impl Pass {
    pub(crate) fn touches(&self) -> &Touches {
        match self {
            Pass::Scene { touches, .. } | Pass::Ldr { touches, .. } => touches,
        }
    }

    pub(crate) fn order(&self) -> u16 {
        match self {
            Pass::Scene { order, .. } | Pass::Ldr { order, .. } => *order,
        }
    }

    pub(crate) fn scene(&self) -> Option<ScenePass> {
        match self {
            Pass::Scene { run, .. } => Some(*run),
            Pass::Ldr { .. } => None,
        }
    }
}

/// `last`: read as the previous frame left it, then written (a history target).
#[derive(Debug)]
pub(crate) struct Touches {
    pub reads: &'static [FrameResource],
    pub last: &'static [FrameResource],
    pub writes: &'static [FrameResource],
}

pub(crate) const fn touches(
    reads: &'static [FrameResource],
    last: &'static [FrameResource],
    writes: &'static [FrameResource],
) -> Touches {
    Touches {
        reads,
        last,
        writes,
    }
}

pub(crate) type ScenePass = fn(&mut super::PostFx, &PassCx, &mut Commands);

/// `None` on a frame it did not run.
pub(crate) type Redraw = fn(&Slots) -> Option<&super::PfxTarget>;

pub(crate) enum LdrRun {
    InPlace(
        fn(&mut super::PostFx, Gpu, &mut wgpu::CommandEncoder, &super::PostFxContext, &EffectCx),
    ),
    /// Told whether it is last; true: it wrote `ctx.output` and the chain skips its copy.
    MayEnd(
        fn(
            &mut super::PostFx,
            Gpu,
            &mut wgpu::CommandEncoder,
            &super::PostFxContext,
            &EffectCx,
            bool,
        ) -> bool,
    ),
    /// Drawn after every other LDR pass, into `ctx.output`; a second replaces the first.
    Finish(fn(&super::PostFx) -> &wgpu::RenderPipeline),
}

#[cfg(test)]
mod chain_size_tests;
#[doc(hidden)]
pub mod completeness;
#[cfg(test)]
mod pack_tests;
#[cfg(test)]
mod tests;
