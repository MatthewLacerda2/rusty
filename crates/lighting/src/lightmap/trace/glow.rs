//! What a ray lands on and crosses.

use glam::Vec3;

use super::super::lights::area::EMIT_OFFSET;
use super::super::rays::{Hit, Tri};
use super::direct::balance;
use super::{Tracer, SURFACE_OFFSET, T_MIN};

impl Tracer<'_> {
    /// `1.0` where a ray along `dir` meets the front of `tri`, `-1.0` a two-sided one's back;
    /// `None` a back nothing draws, which reads black.
    pub(super) fn side(&self, tri: &Tri, dir: Vec3) -> Option<f32> {
        let along = tri.normal().dot(dir);
        if along >= 0.0 {
            let two_sided = self.scene.meshes[tri.mesh as usize]
                .run_at(tri.first)
                .two_sided;
            return (along > 0.0 && two_sided).then_some(-1.0);
        }
        Some(1.0)
    }

    /// Weighed: the ray's density `pdf` against the `chance` an aimed one had of this emitter.
    pub(super) fn glow(
        &self,
        hit: &Hit,
        origin: Vec3,
        dir: Vec3,
        pdf: f32,
        chance: impl Fn(usize) -> f32,
    ) -> Vec3 {
        let tri = &self.rays.tris[hit.tri];
        let Some(k) = self.sources.emitter_at(self.scene, tri) else {
            return Vec3::ZERO;
        };
        let emitter = &self.sources.emitters[k];
        let at = tri.a + tri.e1 * hit.u + tri.e2 * hit.v;
        let front = -dir.dot(tri.normal().normalize_or_zero());
        let cos_emit = match emitter.two_sided {
            true => front.abs(),
            false => front,
        };
        let light = chance(k) * emitter.pdf(at.distance(origin), cos_emit);
        let paint = self.scene.meshes[tri.mesh as usize].paint_at(tri.first);
        let nth = paint.map_or(0, |(_, nth)| nth);
        emitter.radiance(nth, hit.u, hit.v) * balance(pdf, light)
    }

    /// The emitters that stop no ray, up to `hit`; `None` in a scene without any. An aimed ray
    /// sees one laid on a wall `EMIT_OFFSET` in front of it, so this looks as far past `hit`.
    pub(super) fn crossed(
        &self,
        origin: Vec3,
        dir: Vec3,
        hit: &Option<Hit>,
        pdf: f32,
        chance: impl Fn(usize) -> f32,
    ) -> Option<Vec3> {
        if !self.sources.open {
            return None;
        }
        let reach = hit.map_or(f32::MAX, |h| h.t + EMIT_OFFSET);
        let mut sum = Vec3::ZERO;
        let found = |crossed: Hit| {
            if self.side(&self.rays.tris[crossed.tri], dir).is_some() {
                let before = (T_MIN, crossed.t - EMIT_OFFSET);
                let share = self.rays.filtered(origin, dir, before);
                sum += self.glow(&crossed, origin, dir, pdf, &chance) * share;
            }
        };
        self.rays
            .each(origin, dir, (T_MIN, reach), |t| t.glows, found);
        Some(sum)
    }

    /// What the panes before `hit` leave.
    pub(super) fn share(&self, origin: Vec3, dir: Vec3, hit: &Option<Hit>) -> Vec3 {
        let reach = hit.map_or(f32::MAX, |h| h.t);
        self.rays.filtered(origin, dir, (T_MIN, reach))
    }

    /// The point, the normal on the side met and the albedo.
    pub(super) fn surface(&self, hit: &Hit, dir: Vec3) -> Option<(Vec3, Vec3, Vec3)> {
        let tri = &self.rays.tris[hit.tri];
        let side = self.side(tri, dir)?;
        let mesh = &self.scene.meshes[tri.mesh as usize];
        let at = |k: u32| mesh.indices[(tri.first + k) as usize] as usize;
        let w = Vec3::new(1.0 - hit.u - hit.v, hit.u, hit.v);
        let n = (w.x * mesh.normals[at(0)] + w.y * mesh.normals[at(1)] + w.z * mesh.normals[at(2)])
            .try_normalize()
            .unwrap_or(tri.normal().try_normalize().unwrap_or(Vec3::Y))
            * side;
        let point = tri.a + tri.e1 * hit.u + tri.e2 * hit.v;
        if let Some((paint, nth)) = mesh.paint_at(tri.first) {
            let albedo = paint.albedo(nth, hit.u, hit.v);
            return Some((point + n * SURFACE_OFFSET, n, albedo));
        }
        let mut albedo = mesh.run_at(tri.first).albedo;
        if !mesh.colors.is_empty() {
            let color = |k: u32| {
                let [r, g, b, _] = mesh.color_at(at(k)).map(f32::from);
                Vec3::new(r, g, b) / 255.0
            };
            albedo *= w.x * color(0) + w.y * color(1) + w.z * color(2);
        }
        Some((point + n * SURFACE_OFFSET, n, albedo))
    }
}
