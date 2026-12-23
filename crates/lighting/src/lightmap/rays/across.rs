//! What a ray crosses without stopping.

use glam::Vec3;
use rapier3d::parry::partitioning::TraversalAction;
use rapier3d::parry::query::Ray;

use super::{hit, Hit, NodeRay, Rays, Tri};

/// World units, or that share of the way: what lies closer together is one pane, so a ray
/// through the edge two triangles share is tinted once.
const PANE_GAP: f32 = 1e-3;

impl Rays {
    /// Whether `lamp`'s light along `dir` is stopped.
    pub(in crate::lightmap) fn shaded(
        &self,
        lamp: usize,
        origin: Vec3,
        dir: Vec3,
        range: (f32, f32),
    ) -> bool {
        self.occluded_by(origin, dir, range, |i| self.tris[i].shades(lamp))
    }

    /// The share of `lamp`'s light along `dir` that arrives: exactly 0 stopped, exactly 1 clear.
    pub(in crate::lightmap) fn reaching(
        &self,
        lamp: usize,
        origin: Vec3,
        dir: Vec3,
        range: (f32, f32),
    ) -> Vec3 {
        if self.shaded(lamp, origin, dir, range) {
            return Vec3::ZERO;
        }
        self.tint(origin, dir, range, |t| t.dims && t.lamp != lamp as u32)
    }

    /// [`Rays::reaching`] for what a bounce ray sees.
    pub(in crate::lightmap) fn seen_past(
        &self,
        origin: Vec3,
        dir: Vec3,
        range: (f32, f32),
    ) -> Vec3 {
        if self.occluded_by(origin, dir, range, |i| self.tris[i].seen) {
            return Vec3::ZERO;
        }
        self.filtered(origin, dir, range)
    }

    pub(in crate::lightmap) fn filtered(&self, origin: Vec3, dir: Vec3, range: (f32, f32)) -> Vec3 {
        self.tint(origin, dir, range, |t| t.filters)
    }

    fn tint(
        &self,
        origin: Vec3,
        dir: Vec3,
        range: (f32, f32),
        tints: impl Fn(&Tri) -> bool,
    ) -> Vec3 {
        let (mut share, (mut from, to)) = (Vec3::ONE, range);
        while self.panes && share != Vec3::ZERO {
            let Some(hit) = self.closest_of(origin, dir, (from, to), &tints) else {
                break;
            };
            share *= self.crossing(&hit);
            from = hit.t + PANE_GAP.max(hit.t * PANE_GAP);
        }
        share
    }

    /// Every triangle to `keep` crossed between `t_min` and `t_max`, in no order.
    pub(in crate::lightmap) fn each(
        &self,
        origin: Vec3,
        dir: Vec3,
        (t_min, t_max): (f32, f32),
        keep: impl Fn(&Tri) -> bool,
        mut found: impl FnMut(Hit),
    ) {
        self.count();
        let Some(mesh) = self.mesh.as_ref() else {
            return;
        };
        let ray = Ray::new(origin + dir * t_min, dir);
        let reach = t_max - t_min;
        let boxes = NodeRay::new(&ray);
        mesh.bvh().traverse(|node| {
            if boxes.cast(node, reach) == f32::MAX {
                return TraversalAction::Prune;
            }
            let leaf = node.leaf_data().filter(|&i| keep(&self.tris[i as usize]));
            if let Some((i, (toi, w))) = leaf.and_then(|i| Some((i, hit(mesh, i, &ray, reach)?))) {
                found(Hit {
                    tri: i as usize,
                    t: t_min + toi,
                    u: w.y,
                    v: w.z,
                });
            }
            TraversalAction::Continue
        });
    }
}
