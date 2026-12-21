//! Detour's `raycast`, on XZ: it stops leaving over an edge with no polygon beyond, or one the
//! filter refuses; the start is exempt.

use glam::Vec3;

use super::super::poly::{xz, PolyRef};
use super::super::{in_mask, NavigationGraph};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NavRaycastHit {
    pub hit: bool,
    pub position: Vec3,
    pub poly: PolyRef,
}

/// Past this many polygons: a hit.
const MAX_CROSSINGS: usize = 4_096;

impl NavigationGraph {
    /// Off the navmesh: a hit at `from`, as in Unity.
    pub fn raycast_masked(&self, from: Vec3, to: Vec3, mask: u32) -> Option<NavRaycastHit> {
        match self.poly_under(from) {
            Some(start) => Some(self.trace(start, from, to, |a| in_mask(mask, a))),
            None => self.snap(from).map(|poly| NavRaycastHit {
                hit: true,
                position: from,
                poly,
            }),
        }
    }

    pub(crate) fn trace(
        &self,
        start: PolyRef,
        from: Vec3,
        to: Vec3,
        allowed: impl Fn(u8) -> bool,
    ) -> NavRaycastHit {
        self.walk(start, (from, to), allowed).0
    }

    /// With the edge a hit stopped on, when it was one.
    pub(crate) fn walk(
        &self,
        start: PolyRef,
        ray: (Vec3, Vec3),
        allowed: impl Fn(u8) -> bool,
    ) -> (NavRaycastHit, Option<(Vec3, Vec3)>) {
        self.walk_through(start, ray, allowed, &mut Vec::new())
    }

    /// [`Self::walk`], pushing each polygon the ray stood in to `crossed`.
    pub(crate) fn walk_through(
        &self,
        start: PolyRef,
        (from, to): (Vec3, Vec3),
        allowed: impl Fn(u8) -> bool,
        crossed: &mut Vec<PolyRef>,
    ) -> (NavRaycastHit, Option<(Vec3, Vec3)>) {
        let mut on = start;
        crossed.push(on);
        let mut entered = 0.0;
        for _ in 0..MAX_CROSSINGS {
            let Some((t, edge)) = self.exit(on, from, to) else {
                return (self.stop(on, from.lerp(to, entered), true), None);
            };
            let Some(edge) = edge.filter(|_| t < 1.0) else {
                return (self.stop(on, to, false), None);
            };
            let at = from.lerp(to, t);
            // Through a vertex: the furthest walk.
            let mut next: Option<(f32, PolyRef)> = None;
            for p in self.portals(on) {
                if !allowed(self.poly_area(p.to)) || !on_portal(xz(p.a), xz(p.b), xz(at)) {
                    continue;
                }
                let Some((t2, _)) = self.exit(p.to, from, to) else {
                    continue;
                };
                if t2 > t + 1e-6 && next.is_none_or(|(b, r)| t2 > b || (t2 == b && p.to < r)) {
                    next = Some((t2, p.to));
                }
            }
            let Some((_, to_poly)) = next else {
                let c = self.corners(on);
                let wall = (c.at[edge], c.at[(edge + 1) % c.n]);
                return (self.stop(on, at, true), Some(wall));
            };
            (on, entered) = (to_poly, t);
            crossed.push(on);
        }
        (self.stop(on, from.lerp(to, entered), true), None)
    }

    /// The parameter and edge it leaves `r` by; `None` when it misses `r`.
    pub(super) fn exit(&self, r: PolyRef, from: Vec3, to: Vec3) -> Option<(f32, Option<usize>)> {
        let c = self.corners(r);
        let v = c.slice();
        let n = v.len();
        let sign = (0..n)
            .map(|i| v[i].x * v[(i + 1) % n].z - v[(i + 1) % n].x * v[i].z)
            .sum::<f32>()
            .signum();
        let (p0, d) = (xz(from), xz(to) - xz(from));
        let (mut t0, mut t1, mut out) = (0.0f32, 1.0f32, None);
        for i in 0..n {
            let (a, b) = (xz(v[i]), xz(v[(i + 1) % n]));
            let e = b - a;
            let inward = glam::Vec2::new(-e.y, e.x) * sign;
            let num = inward.dot(p0 - a);
            let den = inward.dot(d);
            if den.abs() < 1e-9 {
                if num < -1e-6 {
                    return None;
                }
                continue;
            }
            let t = -num / den;
            if den < 0.0 {
                if t < t1 {
                    (t1, out) = (t, Some(i));
                }
            } else {
                t0 = t0.max(t);
            }
            if t0 > t1 + 1e-6 {
                return None;
            }
        }
        Some((t1.max(0.0), out.filter(|_| t1 < 1.0)))
    }

    fn stop(&self, on: PolyRef, p: Vec3, hit: bool) -> NavRaycastHit {
        let mut position = p;
        position.y = self.closest_on(on, p).y;
        NavRaycastHit {
            hit,
            position,
            poly: on,
        }
    }
}

/// On the portal, not merely beside it.
fn on_portal(a: glam::Vec2, b: glam::Vec2, p: glam::Vec2) -> bool {
    let d = b - a;
    let len = d.length_squared();
    if len == 0.0 {
        return p.distance_squared(a) < 1e-8;
    }
    let t = (p - a).dot(d) / len;
    let off = d.perp_dot(p - a).abs() / len.sqrt();
    let slack = 1e-4 + 8.0 * f32::EPSILON * p.abs().max_element();
    (-1e-4..=1.0 + 1e-4).contains(&t) && off <= slack
}
