//! Two tiles join where a border edge of one overlaps a border edge of the other on the shared
//! line, at heights within a step at both ends of the overlap.

use glam::Vec3;

use super::{PolyRef, Portal, SIDE};
use crate::polymesh::TILE_EDGE;
use crate::{NavigationGraph, TileKey};

/// Distances along a border: z for a side on x, x for a side on z.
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

    /// The stretch of `ours` that `theirs` overlaps within `step` of height, running as `ours`.
    fn overlap(self, ours: (Vec3, Vec3), theirs: (Vec3, Vec3), step: f32) -> Option<(Vec3, Vec3)> {
        let ((lo, hi), (lo2, hi2)) = (self.span(ours), self.span(theirs));
        let (s0, s1) = (lo.max(lo2), hi.min(hi2));
        let near = |t: f32| (self.height(ours, t) - self.height(theirs, t)).abs() <= step;
        if s1 - s0 <= 1e-4 || !(near(s0) && near(s1)) {
            return None;
        }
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

impl NavigationGraph {
    /// The portals over border edge `e` (`a..b`) of a polygon of `tile`, on `side`.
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
