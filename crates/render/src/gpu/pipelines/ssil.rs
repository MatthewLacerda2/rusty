//! The opaque pass of a camera running SSIL: its fragments also leave what SSIL reads. A set apart,
//! so every other camera's shader computes and holds none of it.

use super::specs::{ssil_spec, PipelineSpec};
use super::{FacedPipeline, Facing, LazyPipeline};

/// The scene pass's targets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Targets {
    Colour,
    Velocity,
    /// With SSR's surface.
    Surface,
}

impl Targets {
    pub(crate) const ALL: [Self; 3] = [Self::Colour, Self::Velocity, Self::Surface];

    pub(crate) fn of(velocity: bool, surface: bool) -> Self {
        match (velocity, surface) {
            (false, _) => Self::Colour,
            (true, false) => Self::Velocity,
            (true, true) => Self::Surface,
        }
    }
}

/// The targets, and whether the prepass primed the depth.
pub(crate) type Drawn = (Targets, bool);

pub(crate) struct SsilPipelines {
    /// By targets, unprimed then primed.
    sets: [[FacedPipeline; 2]; 3],
}

impl SsilPipelines {
    pub(super) fn new(make: impl Fn(PipelineSpec) -> FacedPipeline) -> Self {
        Self {
            sets: Targets::ALL.map(|t| [false, true].map(|primed| make(ssil_spec(t, primed)))),
        }
    }

    pub(crate) fn get(&self, drawn: Drawn, facing: Facing) -> &wgpu::RenderPipeline {
        self.set(drawn).get(facing)
    }

    pub(super) fn set(&self, (targets, primed): Drawn) -> &FacedPipeline {
        &self.sets[targets as usize][usize::from(primed)]
    }

    pub(crate) fn lazies(&self) -> impl Iterator<Item = &LazyPipeline> {
        self.sets.iter().flatten().flat_map(FacedPipeline::lazies)
    }
}
