//! One update over frames: six faces, then eight prefilter steps.

use std::ops::Range;

use glam::Vec3;

use crate::ibl::reflection_prefilter::mip_count;
use rusty_scene::{ReflectionProbe, TimeSlicing};

/// Budget units a face.
pub(super) const FACE_COST: u32 = 8;
/// Unity's count.
pub(super) const PREFILTER_STEPS: usize = 8;
pub(super) const FACES: usize = 6;

/// Probes share a capture target.
pub(super) struct Job {
    pub index: usize,
    pub size: u32,
    /// As at the start, so six faces see one place.
    pub probe: ReflectionProbe,
    /// The floating origin then.
    pub origin: Vec3,
    pub faces: usize,
    pub steps: usize,
    /// Newest `Reflection.Render` id covered.
    pub through: u32,
    /// The refresh it started on.
    pub began: u64,
    /// Woken meanwhile: the capture may predate that.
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

/// A dispatch waits for the one before it: its cost in blocks.
pub(super) const DISPATCH: u64 = 256;

/// Faces (`6 * level + face`) `steps` encode.
pub(super) fn step_faces(size: u32, steps: Range<usize>) -> Range<usize> {
    let levels = mip_count(size) as usize;
    let cost = |face: usize| face_cost(size, face);
    let total: u64 = (0..6 * levels).map(cost).sum();
    let before = |step: usize| {
        let mut done = 0;
        let in_earlier = |&face: &usize| {
            let middle = 2 * done + cost(face);
            done += cost(face);
            middle * (PREFILTER_STEPS as u64) < 2 * total * step as u64
        };
        (0..6 * levels).take_while(in_earlier).count()
    };
    before(steps.start)..before(steps.end)
}

pub(super) fn face_cost(size: u32, face: usize) -> u64 {
    u64::from((size >> (face / 6)).max(1).div_ceil(4).pow(2)) + DISPATCH
}

#[cfg(test)]
#[path = "slicing_tests.rs"]
mod tests;
