//! Deterministic without rapier's `enhanced-determinism`: parry's BVH build is a pure function
//! of the triangles, walked on one thread in scalar `f32`.

use glam::Vec3;
use rapier3d::parry::partitioning::{BvhNode, TraversalAction};
use rapier3d::parry::query::details::local_ray_intersection_with_triangle;
use rapier3d::parry::query::Ray;
use rapier3d::parry::shape::TriMesh;

use skins::TriSkin;

#[derive(Clone, Copy, Debug)]
pub struct Tri {
    pub a: Vec3,
    pub e1: Vec3,
    pub e2: Vec3,
    pub mesh: u32,
    pub first: u32,
    pub seen: bool,
    pub blocks: bool,
    /// Emits and stops no ray: a Transparent run's.
    pub glows: bool,
    /// Tints a bounce ray.
    pub filters: bool,
    /// Tints a shadow ray.
    pub dims: bool,
    /// Its place among `Rays`' skins, or `u32::MAX`.
    pub skin: u32,
    /// The light it never shades ([`super::BakeMesh::lamp`]), or [`NO_LAMP`].
    pub lamp: u32,
}

pub const NO_LAMP: u32 = u32::MAX;
pub(super) const NO_SKIN: u32 = u32::MAX;

impl Tri {
    pub(crate) fn new(a: Vec3, b: Vec3, c: Vec3, mesh: u32, first: u32) -> Self {
        Tri {
            a,
            e1: b - a,
            e2: c - a,
            mesh,
            first,
            seen: true,
            blocks: true,
            glows: false,
            filters: false,
            dims: false,
            skin: NO_SKIN,
            lamp: NO_LAMP,
        }
    }

    pub(super) fn shades(&self, lamp: usize) -> bool {
        self.blocks && self.lamp != lamp as u32
    }

    pub(super) fn with(self, seen: bool, blocks: bool) -> Self {
        Tri {
            seen,
            blocks,
            ..self
        }
    }

    pub fn normal(&self) -> Vec3 {
        self.e1.cross(self.e2)
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Hit {
    pub tri: usize,
    /// From the ray's origin.
    pub t: f32,
    pub u: f32,
    pub v: f32,
}

pub(crate) struct Rays {
    pub tris: Vec<Tri>,
    skins: Vec<TriSkin>,
    panes: bool,
    mesh: Option<TriMesh>,
    pub cast: std::sync::atomic::AtomicU64,
    pub direct: std::sync::atomic::AtomicU64,
    /// Off in a real bake: one atomic bumped per ray by every worker would contend.
    counting: bool,
}

impl Rays {
    /// No skins: a Cutout is solid.
    pub(crate) fn build(tris: Vec<Tri>) -> Self {
        Self::with_skins(tris, Vec::new())
    }

    pub(super) fn with_skins(tris: Vec<Tri>, skins: Vec<TriSkin>) -> Self {
        let vertices = tris
            .iter()
            .flat_map(|t| [t.a, t.a + t.e1, t.a + t.e2])
            .collect();
        let indices = (0..tris.len() as u32)
            .map(|i| [3 * i, 3 * i + 1, 3 * i + 2])
            .collect();
        let mesh = (!tris.is_empty())
            .then(|| TriMesh::new(vertices, indices).expect("a non-empty triangle soup"));
        Rays {
            panes: !skins.is_empty() && tris.iter().any(|t| t.filters || t.dims),
            tris,
            skins,
            mesh,
            cast: Default::default(),
            direct: Default::default(),
            // lint: allow(cfg-test-switch) scene's own tests; another crate counts through `Rays::counted`
            counting: cfg!(test),
        }
    }

    pub(crate) fn closest(&self, origin: Vec3, dir: Vec3, t_min: f32, t_max: f32) -> Option<Hit> {
        self.closest_of(origin, dir, (t_min, t_max), |t| t.seen)
    }

    pub(crate) fn closest_of(
        &self,
        origin: Vec3,
        dir: Vec3,
        (t_min, t_max): (f32, f32),
        meets: impl Fn(&Tri) -> bool,
    ) -> Option<Hit> {
        self.count();
        let mesh = self.mesh.as_ref()?;
        let ray = Ray::new(origin + dir * t_min, dir);
        let boxes = NodeRay::new(&ray);
        let (tri, (toi, weights)) = mesh.bvh().find_best(
            t_max - t_min,
            |node, best| boxes.cast(node, best),
            |i, best| match meets(&self.tris[i as usize]) {
                true => hit(mesh, i, &ray, best).filter(|(_, w)| self.is_solid(i, w)),
                false => None,
            },
        )?;
        Some(Hit {
            tri: tri as usize,
            t: t_min + toi,
            u: weights.y,
            v: weights.z,
        })
    }

    pub(crate) fn occluded_by(
        &self,
        origin: Vec3,
        dir: Vec3,
        range: (f32, f32),
        blocks: impl Fn(usize) -> bool,
    ) -> bool {
        self.blocker(origin, dir, range, blocks).is_some()
    }

    pub(crate) fn blocker(
        &self,
        origin: Vec3,
        dir: Vec3,
        (t_min, t_max): (f32, f32),
        blocks: impl Fn(usize) -> bool,
    ) -> Option<usize> {
        self.count();
        let mesh = self.mesh.as_ref()?;
        let ray = Ray::new(origin + dir * t_min, dir);
        let reach = t_max - t_min;
        let boxes = NodeRay::new(&ray);
        let mut blocker = None;
        mesh.bvh().traverse(|node| {
            if boxes.cast(node, reach) == f32::MAX {
                return TraversalAction::Prune;
            }
            if let Some(i) = node.leaf_data() {
                let stops = |(_, w): (f32, Vec3)| self.is_solid(i, &w);
                if blocks(i as usize) && hit(mesh, i, &ray, reach).is_some_and(stops) {
                    blocker = Some(i as usize);
                    return TraversalAction::EarlyExit;
                }
            }
            TraversalAction::Continue
        });
        blocker
    }

    #[cfg(feature = "dev")]
    pub(crate) fn counted(self) -> Self {
        Self {
            counting: true,
            ..self
        }
    }

    pub(crate) fn count_direct(&self) {
        if self.counting {
            self.direct
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
    }

    fn count(&self) {
        if self.counting {
            self.cast.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct NodeRay {
    origin: [f32; 3],
    zero: [bool; 3],
    inv: [f32; 3],
}

// Keep parry's operations in parry's order (no fused multiply-add):
// `node_tests` compares it bit for bit with parry's own node test.
impl NodeRay {
    pub(super) fn new(ray: &Ray) -> Self {
        let d = ray.dir.to_array();
        NodeRay {
            origin: ray.origin.to_array(),
            zero: d.map(|c| c == 0.0),
            inv: d.map(|c| 1.0 / c),
        }
    }

    pub(super) fn cast(&self, node: &BvhNode, max_toi: f32) -> f32 {
        let (mins, maxs) = (node.mins().to_array(), node.maxs().to_array());
        let mut tmin: f32 = 0.0;
        let mut tmax = max_toi;
        for i in 0..3 {
            let o = self.origin[i];
            if self.zero[i] {
                if o < mins[i] || o > maxs[i] {
                    return f32::MAX;
                }
            } else {
                let mut near = (mins[i] - o) * self.inv[i];
                let mut far = (maxs[i] - o) * self.inv[i];
                if near > far {
                    std::mem::swap(&mut near, &mut far);
                }
                tmin = tmin.max(near);
                tmax = tmax.min(far);
                if tmin > tmax {
                    return f32::MAX;
                }
            }
        }
        tmin
    }
}

fn hit(mesh: &TriMesh, i: u32, ray: &Ray, reach: f32) -> Option<(f32, Vec3)> {
    let t = mesh.triangle(i);
    let (inter, weights) = local_ray_intersection_with_triangle(t.a, t.b, t.c, ray)?;
    (inter.time_of_impact < reach).then_some((inter.time_of_impact, weights))
}

mod across;
#[cfg(test)]
mod across_tests;
mod hook;
mod nearest;
mod skins;
pub use hook::{cast, CastAnswer};
pub use skins::triangles;
#[cfg(test)]
mod node_tests;
#[cfg(test)]
mod tests;
