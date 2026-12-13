//! Detour's `optimizePathVisibility`, on a found corridor: where a straight walk from a corner
//! to one further on stays on the mesh, the polygons it crosses replace the corridor's detour.
//! A* picks one entry point per portal, so its corridor can bend where a straight line would do.

use glam::Vec3;

use super::super::poly::{flat, PolyRef};
use super::super::{in_mask, NavigationGraph};

/// Corners ahead a shortcut is tried to, farthest first.
const LOOKAHEAD: usize = 6;

/// How near a point must be to count as on a polygon or at a target, in metres.
const CLOSE: f32 = 1e-3;

impl NavigationGraph {
    pub(super) fn shorten_corridor(
        &self,
        polys: &[PolyRef],
        (first, last): (Vec3, Vec3),
        mask: u32,
    ) -> Vec<PolyRef> {
        let mut path = polys.to_vec();
        let linked = polys
            .windows(2)
            .any(|w| self.portal_between(w[0], w[1]).is_none());
        if linked || path.len() < 3 {
            return path;
        }
        let (mut idx, mut pos) = (0, first);
        for _ in 0..4 * polys.len() + 16 {
            let corners = self.funnel(&path[idx..], (pos, last));
            if corners.len() < 3 {
                break;
            }
            let reach = (corners.len() - 1).min(2 + LOOKAHEAD);
            let shortcut = (2..=reach).rev().find_map(|k| {
                let mut crossed = Vec::new();
                let (hit, _) = self.walk_through(
                    path[idx],
                    (pos, corners[k]),
                    |a| in_mask(mask, a),
                    &mut crossed,
                );
                let end = crossed.last().copied()?;
                let e = path[idx..].iter().rposition(|&p| p == end)? + idx;
                let landed = flat(hit.position, corners[k]) <= CLOSE;
                // A\* weighed the areas: a shortcut stays on those the corridor already crossed.
                let known = |r: &PolyRef| {
                    path[idx..=e]
                        .iter()
                        .any(|q| self.poly_area(*q) == self.poly_area(*r))
                };
                (!hit.hit && landed && crossed.iter().all(known)).then_some((k, e, crossed))
            });
            match shortcut {
                Some((k, e, crossed)) => {
                    let at = idx + crossed.len() - 1;
                    path.splice(idx..=e, crossed);
                    (idx, pos) = (at, corners[k]);
                }
                None => {
                    pos = corners[1];
                    let near = |r: &PolyRef| flat(self.closest_on(*r, pos), pos) <= CLOSE;
                    let Some(j) = path[idx..].iter().position(near) else {
                        break;
                    };
                    idx += j;
                }
            }
        }
        path
    }
}
