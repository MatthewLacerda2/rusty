//! The mesh: one quad a direction, all standing on the object's up axis. Drawn without the
//! `impostor` block it is a star of crossed cards, and its bounds hold every turn of a quad.

use glam::Vec3;

use rusty_asset::convert::glb::{write, Document, Mesh, Node, Primitive};

use super::{Frame, COLUMNS, ROWS, VIEWS};

/// Toward where picture `view` is taken from, and its right.
pub(super) fn axes(view: u32) -> (Vec3, Vec3) {
    let turn = view as f32 * std::f32::consts::TAU / VIEWS as f32;
    let (sin, cos) = turn.sin_cos();
    (Vec3::new(sin, 0.0, cos), Vec3::new(cos, 0.0, -sin))
}

pub(super) fn glb(name: &str, frame: &Frame) -> Vec<u8> {
    let mut quads = Primitive::default();
    for view in 0..VIEWS {
        let (toward, right) = axes(view);
        let first = quads.positions.len() as u32;
        let cell = [view % COLUMNS, view / COLUMNS];
        for (x, y) in [(0, 1), (1, 1), (1, 0), (0, 0)] {
            let side = right * frame.radius * (2 * x - 1) as f32;
            let height = if y == 0 { frame.top } else { frame.bottom };
            quads.positions.push((side + Vec3::Y * height).to_array());
            quads.normals.push(toward.to_array());
            quads.uvs.push([
                (cell[0] + x as u32) as f32 / COLUMNS as f32,
                (cell[1] + y) as f32 / ROWS as f32,
            ]);
        }
        let corners = [0, 1, 2, 0, 2, 3].map(|i| first + i);
        quads.indices.extend(corners);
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
            primitives: vec![quads],
        }],
        ..Default::default()
    })
}
