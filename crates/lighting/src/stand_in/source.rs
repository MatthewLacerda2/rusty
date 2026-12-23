use glam::Vec3;

use super::Geometry;
use crate::lightmap::{BakeScene, Drawn, Hit, Rays, Skin, Tri};

/// The last is solid.
const MAX_PANES: u32 = 8;

pub(super) struct Source<'a> {
    piece: &'a BakeScene,
    drawn: Rays,
    stand_in: Rays,
    /// Surfaces this close to a point lie on it.
    slack: f32,
}

/// Into the stand-in from a point on it.
#[derive(Clone, Copy)]
struct Way {
    from: Vec3,
    normal: Vec3,
    /// To where the stand-in ends.
    depth: f32,
}

impl<'a> Source<'a> {
    pub(super) fn new(piece: &'a BakeScene, geometry: &Geometry) -> Self {
        let corner = |i: u32| geometry.vertices[i as usize].position;
        let tris = geometry.indices.chunks_exact(3).zip(0..);
        let tris = tris.map(|(t, k)| Tri::new(corner(t[0]), corner(t[1]), corner(t[2]), 0, 3 * k));
        let empty = (Vec3::INFINITY, Vec3::NEG_INFINITY);
        let (min, max) = (geometry.vertices.iter()).fold(empty, |(lo, hi), v| {
            (lo.min(v.position), hi.max(v.position))
        });
        Self {
            piece,
            drawn: Rays::drawn(piece),
            stand_in: Rays::build(tris.collect()),
            slack: (max - min).length() * 1e-4,
        }
    }

    /// At `point` on the stand-in's triangle whose first index is `first`.
    pub(super) fn drawn(&self, point: Vec3, first: usize) -> Drawn {
        let normal = self.stand_in.tris[first / 3].normal().normalize_or_zero();
        let from = point + normal * self.slack;
        let ends = |t: &Tri| t.normal().dot(normal) < 0.0;
        // A flat part's back lies on the point.
        let end = (self.stand_in).closest_of(from, -normal, (0.0, f32::MAX), ends);
        let way = Way {
            from,
            normal,
            depth: end.map_or(f32::MAX, |h| h.t + self.slack),
        };
        match self.found(&way) {
            Some(hit) => self.colour(&hit, &way, MAX_PANES),
            None => [Vec3::ONE, Vec3::ZERO],
        }
    }

    /// Behind the point or, if nearer, before it: a simplified mesh cuts corners. Else the nearest.
    fn found(&self, way: &Way) -> Option<Hit> {
        let faces = |t: &Tri| self.faces(t, way.normal);
        let behind = (self.drawn).closest_of(way.from, -way.normal, (0.0, way.depth), faces);
        let Some(behind) = behind else {
            let nearest = self.drawn.nearest(way.from, faces);
            return nearest.or_else(|| self.drawn.nearest(way.from, |_| true));
        };
        let nearer = (0.0, behind.t - 2.0 * self.slack);
        let before = (self.drawn).closest_of(way.from, way.normal, nearer, faces);
        Some(before.unwrap_or(behind))
    }

    fn faces(&self, tri: &Tri, normal: Vec3) -> bool {
        let along = tri.normal().dot(normal);
        let two_sided = || {
            let mesh = &self.piece.meshes[tri.mesh as usize];
            mesh.run_at(tri.first).two_sided
        };
        along > 0.0 || (along < 0.0 && two_sided())
    }

    /// A pane shows what lies behind it as far as it lets it through; over nothing it is solid.
    fn colour(&self, hit: &Hit, way: &Way, panes: u32) -> Drawn {
        let tri = &self.drawn.tris[hit.tri];
        let mesh = &self.piece.meshes[tri.mesh as usize];
        let albedo = finite(mesh.albedo_at(tri.first, hit.u, hit.v));
        let run = mesh.run_at(tri.first);
        let vertex = mesh.color_between(tri.first, hit.u, hit.v);
        let (pane, multiplies, alpha) = match run.skin {
            Skin::Pane { multiplies, .. } => (true, multiplies, vertex.w),
            Skin::Solid | Skin::Cut(_) => (false, false, 1.0),
        };
        let (solid, glow) = match run.unlit {
            // A filter gives no light.
            Some(_) if multiplies => ([albedo, Vec3::ZERO], Vec3::ZERO),
            Some(light) => {
                let whole = finite(light.colour * vertex.truncate());
                ([Vec3::ZERO, whole], whole * light.added * alpha)
            }
            None => {
                let glow = finite(mesh.emission_at(tri.first, hit.u, hit.v));
                ([albedo, glow], glow)
            }
        };
        if !pane {
            return solid;
        }
        let opacity = run.skin.opacity() * alpha;
        let at = tri.a + tri.e1 * hit.u + tri.e2 * hit.v;
        let left = way.depth - (way.from - at).dot(way.normal);
        let behind =
            (panes > 0 && (multiplies || opacity < 1.0)).then(|| self.behind(at, way.normal, left));
        let Some(behind) = behind.flatten() else {
            return solid;
        };
        let [under, light] = self.colour(&behind, way, panes - 1);
        let (through, own) = match multiplies {
            true => (Vec3::ONE.lerp(albedo, opacity), Vec3::ZERO),
            false => (Vec3::splat(1.0 - opacity), solid[0] * opacity),
        };
        [under * through + own, light * through + glow]
    }

    /// Past a pane's point `at`, the wall it lies on included.
    fn behind(&self, at: Vec3, normal: Vec3, depth: f32) -> Option<Hit> {
        let pane = |t: &Tri| {
            let run = self.piece.meshes[t.mesh as usize].run_at(t.first);
            matches!(run.skin, Skin::Pane { .. })
        };
        let meets = |range, panes: bool| {
            let faces = |t: &Tri| pane(t) == panes && self.faces(t, normal);
            self.drawn.closest_of(at, -normal, range, faces)
        };
        let solid = meets((-self.slack, depth), false);
        let before = solid.map_or(depth, |h| h.t);
        meets((self.slack, before), true).or(solid)
    }
}

fn finite(c: Vec3) -> Vec3 {
    match c.is_finite() {
        true => c,
        false => Vec3::ZERO,
    }
}
