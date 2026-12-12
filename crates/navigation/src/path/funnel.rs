//! Detour's `findStraightPath`. The funnel turns only at a portal's end, a corner of the eroded
//! mesh, and never leaves the corridor: no run cuts across an area A\* routed around. Stretches
//! between links are pulled apart.

use glam::Vec3;

use super::super::poly::{orient, PolyRef};
use super::super::{NavigationGraph, OffMeshLinkData};

type Route = (Vec<Vec3>, Vec<(usize, OffMeshLinkData)>);

impl NavigationGraph {
    pub(super) fn pull_route(&self, path: &[PolyRef], ends: (Vec3, Vec3), mask: u32) -> Route {
        let (first, last) = ends;
        let (mut corners, mut links) = (Vec::new(), Vec::new());
        let (mut from, mut at) = (0, first);
        for i in 1..path.len() {
            if self.portal_between(path[i - 1], path[i]).is_some() {
                continue;
            }
            let Some(link) = self.poly_link_between((path[i - 1], path[i]), mask, (at, last))
            else {
                continue;
            };
            corners.extend(self.funnel(&path[from..i], (at, link.start)));
            links.push((corners.len(), link.data));
            (from, at) = (i, link.end);
        }
        corners.extend(self.funnel(&path[from..], (at, last)));
        (corners, links)
    }

    /// `(left, right)` seen walking through.
    fn sides(&self, path: &[PolyRef]) -> Vec<(Vec3, Vec3)> {
        path.windows(2)
            .filter_map(|w| {
                let p = self.portal_between(w[0], w[1])?;
                let c = self.corners(w[0]).centre();
                Some(match orient(c, p.mid(), p.a) > 0.0 {
                    true => (p.a, p.b),
                    false => (p.b, p.a),
                })
            })
            .collect()
    }

    /// The simple stupid funnel.
    pub(super) fn funnel(&self, path: &[PolyRef], (start, end): (Vec3, Vec3)) -> Vec<Vec3> {
        let mut portals = self.sides(path);
        portals.push((end, end));
        let mut corners = vec![start];
        let (mut apex, mut left, mut right) = (start, start, start);
        let (mut left_i, mut right_i) = (0usize, 0usize);
        let mut i = 0;
        // A restart moves the apex on; the cap guards a degenerate corridor.
        let mut steps = 0;
        while i < portals.len() && steps < 4 * portals.len() * portals.len() + 16 {
            steps += 1;
            let (l, r) = portals[i];
            if orient(apex, right, r) >= 0.0 {
                if apex == right || orient(apex, left, r) < 0.0 {
                    (right, right_i) = (r, i + 1);
                } else {
                    apex = left;
                    push_corner(&mut corners, apex);
                    (right, right_i) = (apex, left_i);
                    i = left_i;
                    continue;
                }
            }
            if orient(apex, left, l) <= 0.0 {
                if apex == left || orient(apex, right, l) > 0.0 {
                    (left, left_i) = (l, i + 1);
                } else {
                    apex = right;
                    push_corner(&mut corners, apex);
                    (left, left_i) = (apex, right_i);
                    i = right_i;
                    continue;
                }
            }
            i += 1;
        }
        push_corner(&mut corners, end);
        corners
    }
}

fn push_corner(corners: &mut Vec<Vec3>, p: Vec3) {
    if corners.last() != Some(&p) {
        corners.push(p);
    }
}
