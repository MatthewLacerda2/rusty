//! The shape as a model file.

use rusty_asset::convert::glb::{write, Document, Mesh, Node, Primitive};
use rusty_lighting::plant::Shape;

use glam::Vec3;

pub(super) fn glb(shape: &Shape, name: &str) -> Vec<u8> {
    let mut out = Primitive::default();
    for t in &shape.triangles {
        let [a, b, c] = t.map(|i| shape.corners[i as usize]);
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
