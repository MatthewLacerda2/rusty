//! The *Mesh* shape's births. `rusty_scene` resolves the target.

use std::ops::Range;
use std::sync::Arc;

use glam::{Mat3, Mat4, Vec3};

use crate::{MeshComponent, MeshRevision};
use rusty_asset::mesh_data::Shared;
use rusty_asset::Vertex;
use rusty_core::random::Random;

#[derive(Debug, Default)]
pub enum BirthSource {
    /// The `shape`; a `Mesh` with no surface emits from the point.
    #[default]
    Shape,
    /// The target or its mesh is lost: no births.
    Gone,
    Surface(MeshSurface),
}

/// A turning parent jitters a child's lossy scale by ulps.
const SAME_PROPORTION: f32 = 1e-4;

fn same_proportions(a: Vec3, b: Vec3) -> bool {
    (a - b).abs().cmple(a.max(b) * SAME_PROPORTION).all()
}

/// Cumulative areas in the mesh's own order: derived, so never saved.
#[derive(Debug)]
pub struct AreaTable {
    revision: MeshRevision,
    ranges: Vec<Range<u32>>,
    scale: Vec3,
    /// Each triangle's first index, and the area of it and all before it.
    triangles: Vec<(u32, f64)>,
}

impl AreaTable {
    /// Only `scale`'s proportions count.
    pub fn of(held: Option<&Arc<Self>>, mesh: &MeshComponent, scale: Vec3) -> Arc<Self> {
        let largest = scale.abs().max_element();
        let scale = if largest > 0.0 && largest.is_finite() {
            scale.abs() / largest
        } else {
            Vec3::ZERO
        };
        match held {
            Some(t)
                if t.revision == mesh.revision
                    && t.ranges == mesh.ranges
                    && same_proportions(t.scale, scale) =>
            {
                t.clone()
            }
            _ => Arc::new(Self::build(mesh, scale)),
        }
    }

    fn build(mesh: &MeshComponent, scale: Vec3) -> Self {
        let mut total = 0.0;
        let mut triangles = Vec::new();
        for range in mesh.index_ranges() {
            for first in range.clone().step_by(3) {
                if first + 3 > range.end {
                    break;
                }
                let Some([a, b, c]) = corners(&mesh.vertices, &mesh.indices, first) else {
                    continue;
                };
                let p = |v: &Vertex| Vec3::from_array(v.position) * scale;
                let area = f64::from((p(b) - p(a)).cross(p(c) - p(a)).length());
                if area > 0.0 && area.is_finite() {
                    total += area;
                    triangles.push((first, total));
                }
            }
        }
        Self {
            revision: mesh.revision,
            ranges: mesh.ranges.clone(),
            scale,
            triangles,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.triangles.is_empty()
    }

    fn pick(&self, u: f64) -> Option<u32> {
        let at = u * self.triangles.last()?.1;
        let i = self.triangles.partition_point(|t| t.1 <= at);
        Some(self.triangles.get(i).or(self.triangles.last())?.0)
    }
}

fn corners<'v>(vertices: &'v [Vertex], indices: &[u32], first: u32) -> Option<[&'v Vertex; 3]> {
    let tri = indices.get(first as usize..first as usize + 3)?;
    let v = |i: u32| vertices.get(i as usize);
    Some([v(tri[0])?, v(tri[1])?, v(tri[2])?])
}

/// One target as it stands this tick.
#[derive(Debug)]
pub struct MeshSurface {
    pub vertices: Shared<Vertex>,
    pub indices: Shared<u32>,
    pub table: Arc<AreaTable>,
    pub local_to_world: Mat4,
    /// Empty for a mesh with no skin.
    pub palette: Vec<Mat4>,
}

impl MeshSurface {
    /// World point and face normal for three draws, skinning only three corners.
    pub fn sample(&self, rng: &mut Random) -> Option<(Vec3, Vec3)> {
        let pick = rng.value();
        let (r1, r2) = (rng.value() as f32, rng.value() as f32);
        let first = self.table.pick(pick)?;
        let [a, b, c] = corners(&self.vertices, &self.indices, first)?.map(|v| self.posed(v));
        let root = r1.sqrt();
        let point = a * (1.0 - root) + b * (root * (1.0 - r2)) + c * (root * r2);
        let mirrored = Mat3::from_mat4(self.local_to_world).determinant() < 0.0;
        let normal = (b - a).cross(c - a).normalize_or_zero();
        let normal = if mirrored { -normal } else { normal };
        point.is_finite().then_some((point, normal))
    }

    /// `blend_joints` of `common.wgsl`, then the model matrix.
    fn posed(&self, v: &Vertex) -> Vec3 {
        let mut p = Vec3::from_array(v.position);
        let w = v.joint_weights;
        if !self.palette.is_empty() && w.iter().sum::<f32>() >= 0.01 {
            let joint = |i: usize| {
                let m = self.palette.get(v.joint_indices[i] as usize);
                m.copied().unwrap_or(Mat4::IDENTITY) * w[i]
            };
            p = (joint(0) + joint(1) + joint(2) + joint(3)).transform_point3(p);
        }
        self.local_to_world.transform_point3(p)
    }
}

#[cfg(test)]
#[path = "surface_tests.rs"]
mod tests;
