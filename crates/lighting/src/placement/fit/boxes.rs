use glam::Vec3;

use super::{each, projects, sees};
use crate::lightmap::Rays;
use rusty_scene::{ProbeShape, ReflectionProbe};

/// Rays a side of a face, parallel, from the capture point's plane.
const SIDE: usize = 6;

/// Metres past a wall, by lines across every projected box's faces. A line up a side, or
/// across the floor or the ceiling, passes a wall only when all its rays are stopped: over a
/// crate one gets by.
pub(super) fn through_walls(rays: &Rays, probes: &[ReflectionProbe]) -> Vec<f32> {
    let faces = |_, p: &ReflectionProbe| match projects(p) && p.shape == ProbeShape::Box {
        true => (0..6).flat_map(|f| through_face(rays, p, f)).collect(),
        false => Vec::new(),
    };
    each(probes, faces).concat()
}

/// Faces go two to an axis, the near one first.
pub(in crate::placement) fn through_face(
    rays: &Rays,
    p: &ReflectionProbe,
    face: usize,
) -> Vec<f32> {
    let (axis, far) = (face / 2, face % 2 == 1);
    let (lo, hi) = (p.box_min, p.box_max);
    if !(lo.is_finite() && hi.is_finite() && lo.cmplt(hi).all()) {
        return Vec::new();
    }
    let world = |local: Vec3| p.position + p.rotation * (local - p.position);
    let from = p.position.clamp(lo, hi);
    let (out, reach) = match far {
        true => (Vec3::AXES[axis], hi[axis] - from[axis]),
        false => (-Vec3::AXES[axis], from[axis] - lo[axis]),
    };
    // `a` is up for a side's face.
    let (a, b) = [(1, 2), (0, 2), (1, 0)][axis];
    let past = |i: usize, j: usize| {
        let mut start = from;
        for (side, k) in [(a, i), (b, j)] {
            start[side] = lo[side] + (hi[side] - lo[side]) * (k as f32 + 0.5) / SIDE as f32;
        }
        let start = world(start);
        sees(rays, world(from), start).then(|| {
            let hit = rays.closest(start, p.rotation * out, 0.0, reach);
            hit.map_or(0.0, |h| reach - h.t)
        })
    };
    let grid: [[Option<f32>; SIDE]; SIDE] =
        std::array::from_fn(|i| std::array::from_fn(|j| past(i, j)));
    let least = |line: [Option<f32>; SIDE]| line.into_iter().flatten().reduce(f32::min);
    let mut lines: Vec<Option<f32>> = (0..SIDE).map(|j| least(grid.map(|row| row[j]))).collect();
    if axis == 1 {
        lines.extend(grid.map(least));
    }
    lines.into_iter().flatten().collect()
}
