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

/// Past this many polygons a walk is a hit.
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
        let mut on = start;
        let mut prev: Option<PolyRef> = None;
        let mut entered = 0.0;
        for _ in 0..MAX_CROSSINGS {
            let Some((t, edge)) = self.exit(on, from, to) else {
                return self.stop(on, from.lerp(to, entered), true);
            };
            let Some(edge) = edge.filter(|_| t < 1.0) else {
                return self.stop(on, to, false);
            };
            let at = from.lerp(to, t);
            let next = self
                .portals(on)
                .into_iter()
                .filter(|p| p.edge == edge && Some(p.to) != prev && allowed(self.poly_area(p.to)))
                .find(|p| on_portal(xz(p.a), xz(p.b), xz(at)));
            let Some(next) = next else {
                return self.stop(on, at, true);
            };
            (prev, on, entered) = (Some(on), next.to, t);
        }
        self.stop(on, from.lerp(to, entered), true)
    }

    /// The parameter and edge it leaves `r` by; `None` when it misses `r`.
    fn exit(&self, r: PolyRef, from: Vec3, to: Vec3) -> Option<(f32, Option<usize>)> {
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

/// `p` lies on the portal's line.
fn on_portal(a: glam::Vec2, b: glam::Vec2, p: glam::Vec2) -> bool {
    let d = b - a;
    let len = d.length_squared();
    if len == 0.0 {
        return p.distance_squared(a) < 1e-8;
    }
    let t = (p - a).dot(d) / len;
    (-1e-4..=1.0 + 1e-4).contains(&t)
}
