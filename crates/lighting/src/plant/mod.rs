//! What rays hit in a plant's place: a crown and a trunk in its bounds, in its leaves' colour.
//! `Editor.BakeRayMesh` makes one of an object; the renderer, one of each mesh that has none.

mod shape;
mod tint;

use glam::{Mat4, Vec3};

use rusty_components::mesh::Vertex;

pub use shape::Shape;
pub use tint::{tint, Tint};

/// The crown's share of its leaves' bounds, each way: light passes between the leaves.
pub const DEFAULT_FILL: f32 = 0.85;

/// A triangle's corners, and its area.
pub type Face = ([Vec3; 3], f32);

/// `corners`' triangles through `place`, and their colours summed by area: white, then as the
/// vertices are painted.
pub fn faces_of(vertices: &[Vertex], corners: &[u32], place: Mat4) -> (Vec<Face>, [Vec3; 2]) {
    let (mut white, mut painted) = (Vec3::ZERO, Vec3::ZERO);
    let faces = corners.chunks_exact(3).filter_map(|t| {
        let corner = |i: usize| vertices.get(t[i] as usize);
        let corners = [corner(0)?, corner(1)?, corner(2)?];
        let [a, b, c] = corners.map(|v| place.transform_point3(v.position.into()));
        let area = (b - a).cross(c - a).length() * 0.5;
        let colours = corners.map(|v| {
            let [r, g, b, _] = v.color;
            Vec3::from([r, g, b].map(f32::from)) / 255.0
        });
        white += Vec3::splat(area);
        painted += colours.iter().sum::<Vec3>() / 3.0 * area;
        Some(([a, b, c], area))
    });
    (faces.collect(), [white, painted])
}
