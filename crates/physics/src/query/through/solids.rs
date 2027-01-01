use glam::Vec3;
use rapier3d::prelude::*;

use super::{compound_spans, convex_exit, longest_chord, mesh_faces, mesh_spans, Span};
use crate::world::PhysicsWorld;

/// A stretch of a segment inside a collider. `exit == enter` where no thickness can be read:
/// an open mesh, or one met from its back.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Solid {
    pub id: u32,
    pub enter: f32,
    pub exit: f32,
    /// Cosine to the entry face's normal: times the stretch, the thickness head on.
    pub slant: f32,
}

impl Solid {
    fn face(id: u32, at: f32) -> Self {
        Self {
            id,
            enter: at,
            exit: at,
            slant: 1.0,
        }
    }

    fn of(id: u32, span: &Span, dir: Vec3, length: f32) -> Self {
        Self {
            id,
            enter: span.enter,
            exit: span.exit.map_or(length, |(t, _)| t),
            slant: dir.dot(span.enter_normal).abs().min(1.0),
        }
    }
}

/// Whether a closed mesh goes on past the ray's end, rather than having no back.
fn closes_later(mesh: &TriMesh, pose: &Pose, ray: &Ray, length: f32) -> bool {
    let on = Ray::new(ray.point_at(length), ray.dir);
    let next = mesh_faces(mesh, pose, &on, longest_chord(mesh, pose), 1);
    next.first()
        .is_some_and(|&(_, outward)| outward.dot(ray.dir) > 0.0)
}

/// As [`convex_exit`], a box without the cast; `enter` where that misses.
fn exit_of(shape: &dyn Shape, pose: &Pose, ray: &Ray, enter: f32, length: f32) -> f32 {
    if let Some(cuboid) = shape.as_cuboid() {
        let local = ray.inverse_transform_by(pose);
        let through = cuboid.local_aabb().clip_ray_parameters(&local);
        return through.map_or(enter, |(_, exit)| exit.clamp(enter, length));
    }
    match convex_exit(shape, pose, ray, enter, length) {
        Some((exit, _)) => exit,
        None if shape.contains_point(pose, ray.point_at(length)) => length,
        None => enter,
    }
}

/// `hit` is the ray's first on `shape`; none when it starts inside.
fn solids_of(
    id: u32,
    (shape, pose): (&dyn Shape, &Pose),
    ray: &Ray,
    hit: &RayIntersection,
    length: f32,
    each: &mut impl FnMut(Solid),
) {
    let first = hit.time_of_impact;
    if first <= 0.0 {
        return;
    }
    let solid = |s: &Span| Solid::of(id, s, ray.dir, length);
    if let Some(compound) = shape.as_compound() {
        let spans = compound_spans(compound, pose, ray, length);
        spans.iter().map(solid).for_each(each);
        return;
    }
    let Some(mesh) = shape.as_trimesh() else {
        each(Solid {
            id,
            enter: first,
            exit: exit_of(shape, pose, ray, first, length),
            slant: ray.dir.dot(hit.normal).abs().min(1.0),
        });
        return;
    };
    let mut spans = mesh_spans(mesh, pose, ray, length);
    spans.pop_if(|s| s.exit.is_none() && !closes_later(mesh, pose, ray, length));
    spans.retain(|s| s.enter > 0.0);
    if spans.first().is_none_or(|s| s.enter > first) {
        each(Solid::face(id, first));
    }
    spans.iter().map(solid).for_each(each);
}

impl PhysicsWorld {
    /// `each` solid on `from → to`, in no order, met exactly where [`Self::segment_hit`] would
    /// meet it: one it starts inside is looked past, sensors too.
    pub fn solids_between(
        &self,
        from: Vec3,
        to: Vec3,
        accept: impl Fn(u32) -> bool,
        mut each: impl FnMut(Solid),
    ) {
        let delta = to - from;
        let length = delta.length();
        if length <= 1e-3 {
            return;
        }
        let ray = Ray::new(from, delta / length);
        let predicate = self.handle_accepts(&accept);
        let filter = QueryFilter::default()
            .exclude_sensors()
            .predicate(&predicate);
        for (handle, collider, hit) in self.queries(filter).intersect_ray(ray, length, true) {
            if let Some(&id) = self.collider_to_id.get(&handle) {
                let body = (collider.shape(), collider.position());
                solids_of(id, body, &ray, &hit, length, &mut each);
            }
        }
    }
}

#[cfg(test)]
#[path = "solids_tests.rs"]
mod solids_tests;
