//! Detour's `optimizePathVisibility`: a straight walk between two funnel corners replaces the
//! corridor between them when it ends on the far corner's floor and costs no more than that
//! stretch, each leg charged on its own run.

use glam::Vec3;

use super::super::poly::{flat, PolyRef};
use super::super::{in_mask, NavigationGraph};

/// Corners a shortcut tries ahead, farthest first.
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
            let held = self.held_at(&path, idx, &corners[c..=c + reach]);
            let shortcut = (2..held.len()).rev().find_map(|k| {
                let mut crossed = Vec::new();
                let to = corners[c + k];
                let allowed = |a| in_mask(mask, a);
                let (hit, _) = self.walk_through(path[idx], (pos, to), allowed, &mut crossed);
                let end = crossed.last().copied()?;
                let mut run = path[held[k]..].iter().take_while(|&&r| self.holds(r, to));
                let e = run.position(|&r| r == end)? + held[k];
                let landed = !hit.hit && self.level_with(hit.position, to);
                let detour: f32 = (0..k)
                    .map(|i| {
                        let leg = &path[held[i]..=held[i + 1]];
                        self.line_cost(leg, corners[c + i], corners[c + i + 1])
                    })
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
                    let Some(&j) = held.get(1) else {
                        break;
                    };
                    idx = j;
                    1
                }
            };
            c += k;
        }
        path
    }

    /// Per corner, the first index from the last one's that holds it; stops at an unheld one.
    fn held_at(&self, path: &[PolyRef], from: usize, corners: &[Vec3]) -> Vec<usize> {
        let mut held = vec![from];
        for &p in &corners[1..] {
            let at = *held.last().unwrap_or(&from);
            let Some(j) = path[at..].iter().position(|&r| self.holds(r, p)) else {
                break;
            };
            held.push(at + j);
        }
        held
    }

    /// Within a step of `r`'s floor: another floor at the same x and z does not hold `p`.
    fn holds(&self, r: PolyRef, p: Vec3) -> bool {
        self.level_with(self.closest_on(r, p), p)
    }

    fn level_with(&self, a: Vec3, b: Vec3) -> bool {
        flat(a, b) <= CLOSE && (a.y - b.y).abs() <= self.max_step.max(CLOSE)
    }

    /// A\*'s charge for `from..to` along `polys`, the leg's run: length times area cost.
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
