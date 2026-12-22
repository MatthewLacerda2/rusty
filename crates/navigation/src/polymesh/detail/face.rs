//! One polygon's detail mesh against its spans, cell by cell. Most cells are level with the few
//! triangles over them, which a comparison of heights settles; the rest are sampled.

use glam::{Vec2, Vec3};

use super::super::tree::{closest_flat, first_height, holds};
use super::super::{TilePolyMesh, STAND_TOLERANCE};
use super::EPS;
use crate::{SpanGrid, SpanRef};

struct Tri {
    at: [Vec3; 3],
    /// Each side's corner and its outward unit normal.
    sides: [(Vec2, Vec2); 3],
    /// How far past a side `detail::weights` lets a point in, at most.
    past: f32,
}

impl Tri {
    fn of(at: [Vec3; 3]) -> Option<Self> {
        let xz = at.map(|v| Vec2::new(v.x, v.z));
        let whole = (xz[1] - xz[0]).perp_dot(xz[2] - xz[0]);
        let sides = [0, 1, 2].map(|i| {
            let run = xz[(i + 1) % 3] - xz[i];
            (xz[i], (-run.perp() * whole.signum()).normalize_or_zero())
        });
        let longest = (0..3).map(|i| xz[i].distance(xz[(i + 1) % 3]));
        let past = 2.0 * EPS * longest.fold(0.0, f32::max) + 1e-3;
        (whole != 0.0).then_some(Self { at, sides, past })
    }

    /// How far outside it `p` lies at least, negative within.
    fn outside(&self, p: Vec2) -> f32 {
        let past = self.sides.map(|(a, out)| out.dot(p - a));
        past[0].max(past[1]).max(past[2])
    }
}

pub(in super::super) struct Face {
    corners: Vec<Vec3>,
    tris: Vec<Tri>,
    near: Vec<usize>,
}

impl Face {
    pub fn of(m: &TilePolyMesh, p: usize) -> Self {
        let corners = m.polys[p].vertices().iter();
        Self {
            corners: corners.map(|&v| m.world(m.verts[v as usize])).collect(),
            tris: m.detail_triangles(p).filter_map(Tri::of).collect(),
            near: Vec::new(),
        }
    }

    /// From `s`, centred on `c`, on a quarter-cell lattice brought onto the polygon.
    pub fn strays(&mut self, g: &SpanGrid, s: SpanRef, c: Vec3) -> bool {
        let half = 0.5 * g.grid_spacing;
        let reach = half * std::f32::consts::SQRT_2 + 1e-4;
        let centre = Vec2::new(c.x, c.z);
        let far = || closest_flat(&self.corners, c).distance(centre) > reach + 1e-3;
        if !holds(&self.corners, c) && far() {
            return false;
        }
        self.near.clear();
        let near = self.tris.iter().enumerate();
        let near = near.filter(|(_, t)| t.outside(centre) <= reach + t.past);
        self.near.extend(near.map(|(i, _)| i));
        if self.level(g, s, (centre, half, reach)) {
            return false;
        }
        let steps = [-1.0, -0.5, 0.0, 0.5, 1.0];
        let mut points = steps.iter().flat_map(|&dx| steps.map(|dz| (dx, dz)));
        let inside = [(-half, -half), (-half, half), (half, -half), (half, half)];
        let inside = inside.map(|(x, z)| Vec3::new(c.x + x, 0.0, c.z + z));
        let inside = inside.iter().all(|&p| holds(&self.corners, p));
        points.any(|(dx, dz)| {
            let at = Vec3::new(c.x + dx * half, 0.0, c.z + dz * half);
            let q = match inside {
                true => Vec2::new(at.x, at.z),
                false => closest_flat(&self.corners, at),
            };
            if (q - centre).length() > reach {
                return false;
            }
            let tris = self.near.iter().map(|&i| self.tris[i].at);
            let y = first_height(tris, q).unwrap_or(self.corners[0].y);
            (y - g.surface_y(s, q.x, q.y)).abs() > STAND_TOLERANCE
        })
    }

    /// Every height the lattice can read within half the tolerance: the rest is for rounding.
    fn level(&self, g: &SpanGrid, s: SpanRef, (centre, half, reach): (Vec2, f32, f32)) -> bool {
        let around = [(-half, -half), (-half, half), (half, -half), (half, half)];
        let around = around.map(|(x, z)| centre + Vec2::new(x, z));
        let covered = self
            .near
            .iter()
            .any(|&i| self.tris[i].outside(centre) < -reach);
        // A point in no triangle reads the first corner.
        let gap = (!covered).then(|| self.corners[0].y);
        let own = around.iter().map(|p| g.surface_y(s, p.x, p.y));
        let polygon = self.near.iter().flat_map(|&i| self.tris[i].at.map(|v| v.y));
        let (lo, hi) = own
            .chain(polygon)
            .chain(gap)
            .fold((f32::MAX, f32::MIN), |(lo, hi), y| (lo.min(y), hi.max(y)));
        hi - lo <= 0.5 * STAND_TOLERANCE
    }
}
