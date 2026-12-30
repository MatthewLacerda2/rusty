use glam::Vec3;
use rapier3d::parry::partitioning::BvhNode;
use rapier3d::parry::query::PointQueryWithLocation;

use super::{Hit, Rays, Tri};

impl Rays {
    /// The nearest point of the triangles `meets` takes, a Cutout's holes counted as solid.
    pub(crate) fn nearest(&self, point: Vec3, meets: impl Fn(&Tri) -> bool) -> Option<Hit> {
        self.nearest_within(point, f32::MAX, meets)
    }

    /// The same, nearer than `reach`: a short one looks at little of the level.
    pub(crate) fn nearest_within(
        &self,
        point: Vec3,
        reach: f32,
        meets: impl Fn(&Tri) -> bool,
    ) -> Option<Hit> {
        let mesh = self.mesh.as_ref()?;
        let (tri, (d2, [_, u, v])) = mesh.bvh().find_best(
            (reach * reach).min(f32::MAX),
            |node: &BvhNode, _| {
                point
                    .clamp(node.mins(), node.maxs())
                    .distance_squared(point)
            },
            |i, _| {
                if !meets(&self.tris[i as usize]) {
                    return None;
                }
                let triangle = mesh.triangle(i);
                let (at, place) = triangle.project_local_point_and_get_location(point, false);
                let weights = place.barycentric_coordinates()?;
                Some((at.point.distance_squared(point), weights))
            },
        )?;
        Some(Hit {
            tri: tri as usize,
            t: d2.sqrt(),
            u,
            v,
        })
    }
}
