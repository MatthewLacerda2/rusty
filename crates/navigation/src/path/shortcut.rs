//! Detour's `optimizePathVisibility`: where a straight walk from a funnel corner to a later one
//! stays on the mesh and costs no more, area by area, than the corridor it replaces, its polygons
//! replace that stretch. One funnel serves: past a corner, the funnel's own way on is shortest.

use glam::Vec3;

use super::super::poly::{flat, PolyRef};
use super::super::{in_mask, NavigationGraph};

/// Corners ahead a shortcut is tried to, farthest first.
const LOOKAHEAD: usize = 6;

/// Metres: on a polygon, or at a target.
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
        let corners = self.funnel(polys, (first, last));
        let (mut idx, mut c) = (0, 0);
        while c + 2 < corners.len() {
            let pos = corners[c];
            let reach = (corners.len() - 1 - c).min(2 + LOOKAHEAD);
            let shortcut = (2..=reach).rev().find_map(|k| {
                let mut crossed = Vec::new();
                let to = corners[c + k];
                let allowed = |a| in_mask(mask, a);
                let (hit, _) = self.walk_through(path[idx], (pos, to), allowed, &mut crossed);
                let end = crossed.last().copied()?;
                let e = path[idx..].iter().rposition(|&p| p == end)? + idx;
                let landed = !hit.hit && flat(hit.position, to) <= CLOSE;
                let legs = corners[c..=c + k].windows(2);
                let detour: f32 = legs
                    .map(|w| self.line_cost(&path[idx..=e], w[0], w[1]))
                    .sum();
                let cheaper = landed && self.line_cost(&crossed, pos, to) <= detour + CLOSE;
                cheaper.then_some((k, e, crossed))
            });
            let k = match shortcut {
                Some((k, e, crossed)) => {
                    let at = idx + crossed.len() - 1;
                    path.splice(idx..=e, crossed);
                    idx = at;
                    k
                }
                None => {
                    let next = corners[c + 1];
                    let near = |r: &PolyRef| flat(self.closest_on(*r, next), next) <= CLOSE;
                    let Some(j) = path[idx..].iter().position(near) else {
                        break;
                    };
                    idx += j;
                    1
                }
            };
            c += k;
        }
        path
    }

    /// A\*'s charge for `from..to` through `polys`: each stretch's length times its area cost.
    pub(super) fn line_cost(&self, polys: &[PolyRef], from: Vec3, to: Vec3) -> f32 {
        let (len, mut t, mut cost) = (from.distance(to), 0.0f32, 0.0);
        let mut last = None;
        for &r in polys {
            let Some((out, _)) = self.exit(r, from, to) else {
                continue;
            };
            let out = out.min(1.0);
            if out > t {
                cost += (out - t) * len * self.cost_in(r);
                (t, last) = (out, Some(r));
            }
            if t >= 1.0 {
                break;
            }
        }
        let rest = last.map_or(self.area_cost(0), |r| self.cost_in(r));
        cost + (1.0 - t).max(0.0) * len * rest
    }
}
