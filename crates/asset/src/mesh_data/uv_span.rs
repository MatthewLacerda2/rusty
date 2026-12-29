use glam::{Mat3, Mat4, Vec2, Vec3};

use super::Vertex;

/// A triangle this much thinner than it is long shows nothing, and its UVs are rounding.
const SLIVER: f32 = 1e-5;

/// How far over a mesh one whole unit of its UV0 goes, by the triangle where it goes farthest.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct UvSpan {
    /// Along u, then v: the triangles' largest, by axis, kept apart by the axis each mostly
    /// follows, so a box scaled on one is stretched on that one alone.
    steps: [[Vec3; 3]; 2],
    /// A triangle holds one texel, or a line of them.
    endless: bool,
}

impl UvSpan {
    pub const ENDLESS: Self = Self {
        steps: [[Vec3::ZERO; 3]; 2],
        endless: true,
    };

    pub fn of(vertices: &[Vertex], indices: &[u32]) -> Self {
        let mut span = Self::default();
        for tri in indices.chunks_exact(3) {
            let [Some(a), Some(b), Some(c)] = [0, 1, 2].map(|i| vertices.get(tri[i] as usize))
            else {
                continue;
            };
            span.add([a, b, c]);
        }
        span
    }

    fn add(&mut self, [a, b, c]: [&Vertex; 3]) {
        let edge = |to: &Vertex| Vec3::from_array(to.position) - Vec3::from_array(a.position);
        let turn = |to: &Vertex| Vec2::from_array(to.tex_coords) - Vec2::from_array(a.tex_coords);
        let ((e, f), (s, t)) = ((edge(b), edge(c)), (turn(b), turn(c)));
        let longest = e.length_squared().max(f.length_squared());
        let shown = e.cross(f).length() > longest.max((f - e).length_squared()) * SLIVER;
        if !shown {
            return;
        }
        let steps = [e * t.y - f * s.y, f * s.x - e * t.x].map(|step| step / s.perp_dot(t));
        if !steps.iter().all(|step| step.is_finite()) {
            self.endless = true;
            return;
        }
        for (kept, step) in self.steps.iter_mut().zip(steps) {
            let along = &mut kept[step.abs().max_position()];
            *along = along.max(step.abs());
        }
    }

    /// In metres of the world, along u and v, for a mesh placed by `world`.
    pub fn metres(&self, world: Mat4) -> [f32; 2] {
        if self.endless {
            return [f32::INFINITY; 2];
        }
        let m = Mat3::from_mat4(world);
        // Off its diagonal, a parent's shear.
        let gram = (m.transpose() * m).abs();
        self.steps.map(|steps| {
            let squared = steps.map(|step| step.dot(gram * step));
            squared.into_iter().fold(0.0, f32::max).sqrt()
        })
    }
}

#[cfg(test)]
#[path = "uv_span_tests.rs"]
mod tests;
