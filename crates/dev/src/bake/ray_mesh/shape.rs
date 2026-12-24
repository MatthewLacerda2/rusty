//! The shape: a round crown, its corners on an ellipsoid, on a six-sided trunk.

use std::collections::BTreeMap;

use glam::Vec3;

use rusty_asset::convert::glb::{write, Document, Mesh, Node, Primitive};
use rusty_scene::rehydrate::bounds_of;

use super::measure::{Face, Measured};

const SIDES: usize = 6;

pub(super) struct Shape {
    pub corners: Vec<Vec3>,
    /// Counter-clockwise from outside.
    pub triangles: Vec<[u32; 3]>,
}

impl Shape {
    /// In the wearer's space.
    pub(super) fn of(m: &Measured, fill: f32) -> Self {
        let corners = m.leaves.iter().flat_map(|(f, _)| f.map(|p| p.to_array()));
        let (lo, hi) = bounds_of(corners).expect("it has leaves");
        let (centre, half) = ((lo + hi) * 0.5, (hi - lo) * 0.5 * fill);
        // A flat crown still has an inside.
        let half = half.max(Vec3::splat(half.max_element() * 0.01));
        let mut shape = ball();
        for corner in &mut shape.corners {
            *corner = centre + *corner * half;
        }
        if let Some((foot, radius)) = trunk(&m.wood, lo.y) {
            shape.prism(foot, radius, centre);
        }
        let mirrored = m.to_wearer.determinant() < 0.0;
        for corner in &mut shape.corners {
            *corner = m.to_wearer.transform_point3(*corner);
        }
        if mirrored {
            shape.triangles.iter_mut().for_each(|t| t.swap(1, 2));
        }
        shape
    }

    /// From its foot up into the crown, whose middle is `top`; no lid.
    fn prism(&mut self, foot: Vec3, radius: f32, top: Vec3) {
        let first = self.corners.len() as u32;
        for side in 0..SIDES {
            let turn = side as f32 / SIDES as f32 * std::f32::consts::TAU;
            let out = Vec3::new(turn.sin(), 0.0, turn.cos()) * radius;
            self.corners.extend([foot + out, top + out]);
        }
        for side in 0..SIDES as u32 {
            let next = (side + 1) % SIDES as u32;
            let [a, b, c, d] = [side * 2, next * 2, next * 2 + 1, side * 2 + 1].map(|i| first + i);
            self.triangles.extend([[a, b, c], [a, c, d]]);
        }
    }

    pub(super) fn glb(&self, name: &str) -> Vec<u8> {
        let mut out = Primitive::default();
        for t in &self.triangles {
            let [a, b, c] = t.map(|i| self.corners[i as usize]);
            let normal = (b - a).cross(c - a).normalize_or(Vec3::Y);
            for corner in [a, b, c] {
                out.indices.push(out.positions.len() as u32);
                out.positions.push(corner.to_array());
                out.normals.push(normal.to_array());
            }
        }
        let node = Node {
            mesh: Some(0),
            ..Node::new(name)
        };
        write(&Document {
            nodes: vec![node],
            roots: vec![0],
            meshes: vec![Mesh {
                name: name.into(),
                primitives: vec![out],
            }],
            ..Default::default()
        })
    }
}

/// Its foot and its radius, measured under the crown, where branches do not widen it.
fn trunk(wood: &[Face], crown: f32) -> Option<(Vec3, f32)> {
    let middle = |f: &Face| (f.0[0] + f.0[1] + f.0[2]) / 3.0;
    let bare: Vec<&Face> = wood.iter().filter(|f| middle(f).y < crown).collect();
    let bare = match bare.is_empty() {
        true => wood.iter().collect(),
        false => bare,
    };
    let area: f32 = bare.iter().map(|f| f.1).sum();
    if !(area > 0.0 && area.is_finite()) {
        return None;
    }
    let mean = |of: &dyn Fn(&Face) -> Vec3| bare.iter().map(|f| of(f) * f.1).sum::<Vec3>() / area;
    let axis = mean(&middle);
    let apart = |p: Vec3| (p.x - axis.x).hypot(p.z - axis.z);
    let radius = mean(&|f| Vec3::splat(f.0.map(apart).iter().sum::<f32>() / 3.0)).x;
    let bottom = (wood.iter().flat_map(|f| f.0)).fold(f32::INFINITY, |low, p| low.min(p.y));
    (radius > 0.0).then_some((Vec3::new(axis.x, bottom, axis.z), radius))
}

/// Of radius 1: an icosahedron, each face cut in four.
fn ball() -> Shape {
    let long = (1.0 + 5f32.sqrt()) / 2.0;
    let mut corners: Vec<Vec3> = Vec::new();
    for (a, b) in [(-1.0, long), (1.0, long), (-1.0, -long), (1.0, -long)] {
        corners.push(Vec3::new(a, b, 0.0).normalize());
    }
    for (a, b) in [(-1.0, long), (1.0, long), (-1.0, -long), (1.0, -long)] {
        corners.push(Vec3::new(0.0, a, b).normalize());
    }
    for (a, b) in [(long, -1.0), (long, 1.0), (-long, -1.0), (-long, 1.0)] {
        corners.push(Vec3::new(a, 0.0, b).normalize());
    }
    let coarse: [[u32; 3]; 20] = [
        [0, 11, 5],
        [0, 5, 1],
        [0, 1, 7],
        [0, 7, 10],
        [0, 10, 11],
        [1, 5, 9],
        [5, 11, 4],
        [11, 10, 2],
        [10, 7, 6],
        [7, 1, 8],
        [3, 9, 4],
        [3, 4, 2],
        [3, 2, 6],
        [3, 6, 8],
        [3, 8, 9],
        [4, 9, 5],
        [2, 4, 11],
        [6, 2, 10],
        [8, 6, 7],
        [9, 8, 1],
    ];
    let mut halves = BTreeMap::new();
    let mut half = |a: u32, b: u32| {
        *halves.entry((a.min(b), a.max(b))).or_insert_with(|| {
            corners.push((corners[a as usize] + corners[b as usize]).normalize());
            corners.len() as u32 - 1
        })
    };
    let mut triangles = Vec::with_capacity(80);
    for [a, b, c] in coarse {
        let (ab, bc, ca) = (half(a, b), half(b, c), half(c, a));
        triangles.extend([[a, ab, ca], [b, bc, ab], [c, ca, bc], [ab, bc, ca]]);
    }
    Shape { corners, triangles }
}
