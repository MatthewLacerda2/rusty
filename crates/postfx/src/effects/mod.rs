use crate::params::Gate;
use rusty_gpu::commands::Commands;
use rusty_gpu::frame::graph::FrameResource;

pub mod assemble;
mod context;
pub mod declared;
mod list;
mod passes;
mod slots;
pub mod textures;

// sorted: one module per effect (or family of effects); none reads another
pub mod bloom;
pub mod custom_effects;
pub mod depth_of_field;
pub mod exposure;
pub mod fxaa;
pub mod grading;
pub mod lens;
pub mod lens_flare;
pub mod motion_blur;

pub use context::{EffectCx, Gpu, GradeCx, HistoryCx, PassCx};
pub use list::{Effects, Placed};
pub use passes::ChainPasses;
pub use slots::Slots;
pub use textures::CompositeTexture;

use grading::{color_adjustments, color_lookup, lift_gamma_gain, tonemapping, white_balance};
use lens::{chromatic_aberration, film_grain, vignette};

pub(crate) static POST_EFFECTS: &[PostEffect] = &[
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

pub struct PostEffect {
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
pub enum History {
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
pub enum Phase {
    Hdr,
    Display,
}

pub struct Composite {
    pub phase: Phase,
    pub order: u16,
    pub function: &'static str,
    pub slots: usize,
    pub textures: &'static [CompositeTexture],
    /// Its passes' targets.
    pub reads: &'static [FrameResource],
    pub pack: fn(&EffectCx, &mut [[f32; 4]]),
}

pub struct Grade {
    pub order: u16,
    pub function: &'static str,
    pub slots: usize,
    pub pack: fn(&GradeCx, &mut [[f32; 4]]),
}

pub enum Pass {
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
    pub fn touches(&self) -> &Touches {
        match self {
            Pass::Scene { touches, .. } | Pass::Ldr { touches, .. } => touches,
        }
    }

    pub fn order(&self) -> u16 {
        match self {
            Pass::Scene { order, .. } | Pass::Ldr { order, .. } => *order,
        }
    }

    pub fn scene(&self) -> Option<ScenePass> {
        match self {
            Pass::Scene { run, .. } => Some(*run),
            Pass::Ldr { .. } => None,
        }
    }
}

/// `last`: read as the previous frame left it, then written (a history target).
#[derive(Debug)]
pub struct Touches {
    pub reads: &'static [FrameResource],
    pub last: &'static [FrameResource],
    pub writes: &'static [FrameResource],
}

pub const fn touches(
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

pub type ScenePass = fn(&mut super::PostFx, &PassCx, &mut Commands);

/// `None` on a frame it did not run.
pub type Redraw = fn(&Slots) -> Option<&super::PfxTarget>;

pub enum LdrRun {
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

#[doc(hidden)]
pub mod completeness;
#[cfg(test)]
mod pack_tests;
#[cfg(test)]
mod tests;
