//! Polygons join across a shared edge, or a tile border edge the next tile's overlaps within a
//! step (Detour's portal).

mod links;
mod locate;
mod log;

use glam::{Vec2, Vec3};

pub(crate) use links::PolyLinks;
pub(crate) use log::PolyLog;

use crate::polymesh::{Poly, TilePolyMesh, MAX_POLY_VERTS, NO_NEIGHBOUR, TILE_EDGE};
use crate::{NavigationGraph, TileKey};

/// Ties in a query break on this order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PolyRef {
    pub tile: TileKey,
    pub poly: u16,
}

/// Across border side 0 −x, 1 +z, 2 +x, 3 −z.
const SIDE: [(i32, i32); 4] = [(-1, 0), (0, 1), (1, 0), (0, -1)];

/// The first `n` are set.
pub(crate) struct Corners {
    pub at: [Vec3; MAX_POLY_VERTS],
    pub n: usize,
}

impl Corners {
    pub(crate) fn slice(&self) -> &[Vec3] {
        &self.at[..self.n]
    }

    pub(crate) fn centre(&self) -> Vec3 {
        self.slice().iter().copied().sum::<Vec3>() / self.n.max(1) as f32
    }

    /// On XZ, edges included.
    pub(crate) fn contains(&self, p: Vec3) -> bool {
        let c = self.slice();
        let n = c.len();
        let sign = signed_area(c).signum();
        n >= 3 && (0..n).all(|i| orient(c[i], c[(i + 1) % n], p) * sign >= -1e-6)
    }
}

/// Positive when `c` lies left of `a → b`, x right and z up.
pub(crate) fn orient(a: Vec3, b: Vec3, c: Vec3) -> f32 {
    (b.x - a.x) * (c.z - a.z) - (b.z - a.z) * (c.x - a.x)
}

fn signed_area(c: &[Vec3]) -> f32 {
    let n = c.len();
    (0..n)
        .map(|i| c[i].x * c[(i + 1) % n].z - c[(i + 1) % n].x * c[i].z)
        .sum()
}

pub(crate) fn xz(v: Vec3) -> Vec2 {
    Vec2::new(v.x, v.z)
}

/// No move costs less, a climb included.
pub(crate) fn flat(a: Vec3, b: Vec3) -> f32 {
    xz(a).distance(xz(b))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Portal {
    pub to: PolyRef,
    pub edge: usize,
    pub a: Vec3,
    pub b: Vec3,
}

impl Portal {
    pub(crate) fn mid(&self) -> Vec3 {
        (self.a + self.b) * 0.5
    }

    /// Least `|from - x| + |x - to|`, on XZ.
    pub(crate) fn entry(&self, from: Vec3, to: Vec3) -> Vec3 {
        let (a, b, p, mut q) = (xz(self.a), xz(self.b), xz(from), xz(to));
        let d = b - a;
        let side = |v: Vec2| d.perp_dot(v - a);
        if d.length_squared() == 0.0 {
            return self.a;
        }
        if side(p) * side(q) > 0.0 {
            let n = d.perp().normalize();
            q -= 2.0 * n * n.dot(q - a);
        }
        let e = q - p;
        let den = d.perp_dot(e);
        let t = match den.abs() > 1e-12 {
            true => ((p - a).perp_dot(e) / den).clamp(0.0, 1.0),
            false => ((p - a).dot(d) / d.length_squared()).clamp(0.0, 1.0),
        };
        self.a.lerp(self.b, t)
    }
}

impl NavigationGraph {
    pub(crate) fn poly(&self, r: PolyRef) -> Option<(&TilePolyMesh, &Poly)> {
        let m = self.polygons.get(&r.tile)?;
        Some((m, m.polys.get(r.poly as usize)?))
    }

    /// 0 for a polygon that is gone.
    pub(crate) fn poly_area(&self, r: PolyRef) -> u8 {
        self.poly(r).map_or(0, |(_, p)| p.area)
    }

    pub(crate) fn corners(&self, r: PolyRef) -> Corners {
        let mut out = Corners {
            at: [Vec3::ZERO; MAX_POLY_VERTS],
            n: 0,
        };
        if let Some((m, p)) = self.poly(r) {
            for (i, &v) in p.vertices().iter().enumerate() {
                out.at[i] = m.world(m.verts[v as usize]);
            }
            out.n = p.vertices().len();
        }
        out
    }

    /// Nearest on XZ, at the detail height.
    pub(crate) fn closest_on(&self, r: PolyRef, p: Vec3) -> Vec3 {
        match self.polygons.get(&r.tile) {
            Some(m) if (r.poly as usize) < m.polys.len() => m.closest_point(r.poly as usize, p),
            _ => p,
        }
    }

    pub fn poly_refs(&self) -> impl Iterator<Item = PolyRef> + '_ {
        self.polygons.iter().flat_map(|(&tile, m)| {
            (0..m.polys.len() as u16).map(move |poly| PolyRef { tile, poly })
        })
    }

    /// A border portal is clipped to what both edges share.
    pub(crate) fn portals(&self, r: PolyRef) -> Vec<Portal> {
        let mut out = Vec::new();
        let Some((m, p)) = self.poly(r) else {
            return out;
        };
        let vs = p.vertices();
        let n = vs.len();
        for (e, &nei) in p.neighbours().iter().enumerate() {
            let a = m.world(m.verts[vs[e] as usize]);
            let b = m.world(m.verts[vs[(e + 1) % n] as usize]);
            if nei == NO_NEIGHBOUR {
                continue;
            }
            if nei & TILE_EDGE == 0 {
                let to = PolyRef {
                    tile: r.tile,
                    poly: nei,
                };
                out.push(Portal { to, edge: e, a, b });
                continue;
            }
            self.border_portals(r.tile, (nei & 3) as usize, (e, a, b), &mut out);
        }
        out
    }

    fn border_portals(
        &self,
        tile: TileKey,
        side: usize,
        edge: (usize, Vec3, Vec3),
        out: &mut Vec<Portal>,
    ) {
        let (e, a, b) = edge;
        let next = (tile.0 + SIDE[side].0, tile.1 + SIDE[side].1);
        let Some(m) = self.polygons.get(&next) else {
            return;
        };
        let back = TILE_EDGE | ((side as u16 + 2) & 3);
        let along = |v: Vec3| if side % 2 == 0 { v.z } else { v.x };
        let (lo, hi) = (along(a).min(along(b)), along(a).max(along(b)));
        let height = |p: Vec3, q: Vec3, t: f32| {
            let (s0, s1) = (along(p), along(q));
            match s1 != s0 {
                true => p.y + (q.y - p.y) * ((t - s0) / (s1 - s0)),
                false => p.y.max(q.y),
            }
        };
        for (i, q) in m.polys.iter().enumerate() {
            let qv = q.vertices();
            let k = qv.len();
            for (f, &nei) in q.neighbours().iter().enumerate() {
                if nei != back {
                    continue;
                }
                let c = m.world(m.verts[qv[f] as usize]);
                let d = m.world(m.verts[qv[(f + 1) % k] as usize]);
                let (lo2, hi2) = (along(c).min(along(d)), along(c).max(along(d)));
                let (s0, s1) = (lo.max(lo2), hi.min(hi2));
                if s1 - s0 <= 1e-4 {
                    continue;
                }
                let near = |t: f32| (height(a, b, t) - height(c, d, t)).abs() <= self.max_step;
                if !(near(s0) && near(s1)) {
                    continue;
                }
                let point = |t: f32| {
                    let mut v = a.lerp(
                        b,
                        if along(b) != along(a) {
                            (t - along(a)) / (along(b) - along(a))
                        } else {
                            0.0
                        },
                    );
                    v.y = height(a, b, t);
                    v
                };
                let (p0, p1) = match along(a) <= along(b) {
                    true => (point(s0), point(s1)),
                    false => (point(s1), point(s0)),
                };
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

    pub(crate) fn portal_between(&self, a: PolyRef, b: PolyRef) -> Option<Portal> {
        self.portals(a).into_iter().find(|p| p.to == b)
    }
}

#[cfg(test)]
mod tests;
