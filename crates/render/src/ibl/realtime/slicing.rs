//! One update spread over frames: six faces, then eight prefilter steps.

use std::ops::Range;

use glam::Vec3;

use rusty_scene::{ReflectionProbe, TimeSlicing};

/// The budget counts eighths of a face render.
pub(super) const FACE_COST: u32 = 8;
/// Unity's count. A step costs a unit: a whole prefilter counts as one face.
pub(super) const PREFILTER_STEPS: usize = 8;
pub(super) const FACES: usize = 6;

/// One at a time: probes share a capture target.
pub(super) struct Job {
    pub index: usize,
    pub size: u32,
    /// As at the start, so six faces see one place.
    pub probe: ReflectionProbe,
    /// The floating origin then.
    pub origin: Vec3,
    pub faces: usize,
    pub steps: usize,
    /// The newest `Reflection.Render` id it covers.
    pub through: u32,
    /// The refresh it started on.
    pub began: u64,
    /// A wake fell during it: what it captured may predate it.
    pub outdated: bool,
}

impl Job {
    pub(super) fn done(&self) -> bool {
        self.faces == FACES && self.steps == PREFILTER_STEPS
    }
}

/// `(faces, steps)` this frame does of those left. A sliced update never does both.
pub(super) fn allowance(
    slicing: TimeSlicing,
    (faces, steps): (usize, usize),
    units: u32,
) -> (usize, usize) {
    let afford = (units / FACE_COST) as usize;
    let now = match slicing {
        TimeSlicing::IndividualFaces => faces.min(afford).min(1),
        TimeSlicing::AllFacesAtOnce | TimeSlicing::NoTimeSlicing => faces.min(afford),
    };
    let left = units - now as u32 * FACE_COST;
    let filtered = match slicing {
        TimeSlicing::NoTimeSlicing if now == faces => steps.min(left as usize),
        TimeSlicing::NoTimeSlicing => 0,
        _ if faces > 0 => 0,
        _ => steps.min(left as usize).min(1),
    };
    (now, filtered)
}

/// Step `step`'s share of `items` pieces of work.
pub(super) fn step_items(items: usize, step: usize) -> Range<usize> {
    let at = |s: usize| (s * items).div_ceil(PREFILTER_STEPS);
    at(step)..at(step + 1)
}

#[cfg(test)]
#[path = "slicing_tests.rs"]
mod tests;
