//! Tiles join where their border edges overlap, over the part within a step in height.

use glam::Vec3;

use super::{PolyRef, Portal, SIDE};

/// Of `max_step`: a border edge's most height error (`polymesh::simplify`). Both tiles read one
/// corner height where an agent crosses, so they differ by at most `2 × 0.25 × max_step`, half a
/// step.
pub(crate) const BORDER_RISE_OF_STEP: f32 = 0.25;
use crate::polymesh::TILE_EDGE;
use crate::{NavigationGraph, TileKey};

/// Along a border: z on an x side, x on a z side.
#[derive(Clone, Copy)]
struct Line(bool);

impl Line {
    fn at(self, v: Vec3) -> f32 {
        if self.0 {
            v.z
        } else {
            v.x
        }
    }

    /// The height of edge `p..q` at `t` along the line.
    fn height(self, (p, q): (Vec3, Vec3), t: f32) -> f32 {
        let (s0, s1) = (self.at(p), self.at(q));
        match s1 != s0 {
            true => p.y + (q.y - p.y) * ((t - s0) / (s1 - s0)),
            false => p.y.max(q.y),
        }
    }

    fn span(self, (p, q): (Vec3, Vec3)) -> (f32, f32) {
        (self.at(p).min(self.at(q)), self.at(p).max(self.at(q)))
    }

    /// The stretch of `ours` that `theirs` overlaps within `step`, running as `ours`.
    fn overlap(self, ours: (Vec3, Vec3), theirs: (Vec3, Vec3), step: f32) -> Option<(Vec3, Vec3)> {
        let ((lo, hi), (lo2, hi2)) = (self.span(ours), self.span(theirs));
        let (s0, s1) = within(
            (lo.max(lo2), hi.min(hi2)),
            |t| self.height(ours, t) - self.height(theirs, t),
            step,
        )?;
        let (a, b) = ours;
        let point = |t: f32| {
            let run = self.at(b) - self.at(a);
            let mut v = a.lerp(
                b,
                if run != 0.0 {
                    (t - self.at(a)) / run
                } else {
                    0.0
                },
            );
            v.y = self.height(ours, t);
            v
        };
        Some(match self.at(a) <= self.at(b) {
            true => (point(s0), point(s1)),
            false => (point(s1), point(s0)),
        })
    }
}

/// Where in `s0..s1` the linear `|gap| <= step`.
fn within((s0, s1): (f32, f32), gap: impl Fn(f32) -> f32, step: f32) -> Option<(f32, f32)> {
    if s1 - s0 <= 1e-4 {
        return None;
    }
    let (g0, g1) = (gap(s0), gap(s1));
    let (lo, hi) = match g1 != g0 {
        true => {
            let (u, v) = ((-step - g0) / (g1 - g0), (step - g0) / (g1 - g0));
            (u.min(v).max(0.0), u.max(v).min(1.0))
        }
        false if g0.abs() <= step => (0.0, 1.0),
        false => return None,
    };
    let (a, b) = (s0 + (s1 - s0) * lo, s0 + (s1 - s0) * hi);
    (b - a > 1e-4).then_some((a, b))
}

impl NavigationGraph {
    /// The portals over border edge `e` of a `tile` polygon, on `side`.
    pub(super) fn border_portals(
        &self,
        tile: TileKey,
        side: usize,
        (e, a, b): (usize, Vec3, Vec3),
        out: &mut Vec<Portal>,
    ) {
        let next = (tile.0 + SIDE[side].0, tile.1 + SIDE[side].1);
        let Some(m) = self.polygons.get(&next) else {
            return;
        };
        let back = TILE_EDGE | ((side as u16 + 2) & 3);
        let line = Line(side.is_multiple_of(2));
        for (i, q) in m.polys.iter().enumerate() {
            let qv = q.vertices();
            for (f, &nei) in q.neighbours().iter().enumerate() {
                if nei != back {
                    continue;
                }
                let c = m.world(m.verts[qv[f] as usize]);
                let d = m.world(m.verts[qv[(f + 1) % qv.len()] as usize]);
                if let Some((p0, p1)) = line.overlap((a, b), (c, d), self.max_step) {
                    let to = PolyRef {
                        tile: next,
                        poly: i as u16,
                    };
                    out.push(Portal {
                        to,
                        edge: e,
                        a: p0,
                        b: p1,
                    });
                }
            }
        }
    }
}
