//! The opaque pass of a camera running SSIL: its fragments also leave what SSIL reads. A set apart,
//! so every other camera's shader computes and holds none of it.

use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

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
    asked: AtomicU32,
}

impl SsilPipelines {
    pub(super) fn new(make: impl Fn(PipelineSpec) -> FacedPipeline) -> Self {
        Self {
            sets: Targets::ALL.map(|t| [false, true].map(|primed| make(ssil_spec(t, primed)))),
            asked: AtomicU32::new(0),
        }
    }

    pub(crate) fn get(&self, (targets, primed): Drawn, facing: Facing) -> &wgpu::RenderPipeline {
        self.sets[targets as usize][usize::from(primed)].get(facing)
    }

    /// Whether this is the first time it is asked for.
    pub(super) fn first_ask(&self, (targets, primed): Drawn, facing: Facing) -> bool {
        let at = (targets as usize * 2 + usize::from(primed)) * Facing::ALL.len();
        let bit = 1 << (at + facing as usize);
        self.asked.load(Relaxed) & bit == 0 && self.asked.fetch_or(bit, Relaxed) & bit == 0
    }

    pub(crate) fn lazies(&self) -> impl Iterator<Item = &LazyPipeline> {
        self.sets.iter().flatten().flat_map(FacedPipeline::lazies)
    }
}
