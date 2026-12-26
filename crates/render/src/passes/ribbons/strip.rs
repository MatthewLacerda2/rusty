use glam::Vec3;

use rusty_components::{RibbonStyle, TextureMode};

/// Fields and `ATTRIBS` match `ribbons.wgsl`'s `VertexInput`: change the two together.
#[repr(C)]
#[derive(Copy, Clone, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct RibbonVertex {
    pub(crate) center: [f32; 3],
    pub(crate) side: f32,
    pub(crate) tangent: [f32; 3],
    pub(crate) width: f32,
    pub(crate) color: [f32; 4],
    pub(crate) u: f32,
}

impl RibbonVertex {
    const ATTRIBS: [wgpu::VertexAttribute; 6] = wgpu::vertex_attr_array![
        0 => Float32x3,
        1 => Float32,
        2 => Float32x3,
        3 => Float32,
        4 => Float32x4,
        5 => Float32,
    ];

    pub(crate) fn desc() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<RibbonVertex>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &Self::ATTRIBS,
        }
    }
}

/// Metres: closer points merge, since a zero-length segment has no direction.
const MERGE: f32 = 1e-5;

/// One strip's working lists, kept from strip to strip.
#[derive(Default)]
pub(crate) struct Line {
    points: Vec<Vec3>,
    /// The length of the line up to each point.
    lengths: Vec<f32>,
}

impl Line {
    fn merge(&mut self, points: impl IntoIterator<Item = Vec3>) {
        self.points.clear();
        self.lengths.clear();
        let mut length = 0.0;
        for p in points.into_iter().filter(|p| p.is_finite()) {
            if let Some(&last) = self.points.last() {
                let step = last.distance(p);
                if step <= MERGE {
                    continue;
                }
                length += step;
            }
            self.points.push(p);
            self.lengths.push(length);
        }
    }

    fn close(&mut self) {
        let (first, last) = (self.points[0], self.points[self.points.len() - 1]);
        let length = self.lengths[self.lengths.len() - 1];
        self.lengths.push(length + last.distance(first));
        self.points.push(first);
    }
}

/// `points` in world space. Returns the indices added: 0 when under two distinct points remain.
pub(crate) fn build(
    points: impl IntoIterator<Item = Vec3>,
    looping: bool,
    style: &RibbonStyle,
    line: &mut Line,
    vertices: &mut Vec<RibbonVertex>,
    indices: &mut Vec<u32>,
) -> u32 {
    line.merge(points);
    if line.points.len() < 2 {
        return 0;
    }
    let closed = looping && line.points.len() > 2;
    if closed {
        line.close();
    }
    let (points, lengths) = (&line.points[..], &line.lengths[..]);
    let total = lengths[lengths.len() - 1];
    let base = vertices.len() as u32;
    vertices.reserve(2 * points.len());
    for (i, (&center, &length)) in points.iter().zip(lengths).enumerate() {
        let t = if total > 0.0 { length / total } else { 0.0 };
        let u = match style.texture_mode {
            TextureMode::Stretch => t,
            TextureMode::Tile => length,
        };
        let vertex = RibbonVertex {
            center: center.to_array(),
            side: -1.0,
            tangent: tangent_at(points, i, closed).to_array(),
            width: style.width.evaluate(t),
            color: style.color.evaluate(t),
            u,
        };
        vertices.extend_from_slice(&[
            vertex,
            RibbonVertex {
                side: 1.0,
                ..vertex
            },
        ]);
    }
    let segments = points.len() as u32 - 1;
    indices.reserve(6 * segments as usize);
    for s in 0..segments {
        let a = base + 2 * s;
        indices.extend_from_slice(&[a, a + 1, a + 2, a + 1, a + 3, a + 2]);
    }
    segments * 6
}

fn tangent_at(line: &[Vec3], i: usize, closed: bool) -> Vec3 {
    let last = line.len() - 1;
    let prev = match (i, closed) {
        (0, true) => line[last - 1],
        (0, false) => line[0],
        _ => line[i - 1],
    };
    let next = match (i == last, closed) {
        (true, true) => line[1],
        (true, false) => line[last],
        _ => line[i + 1],
    };
    (next - prev).normalize_or_zero()
}

#[cfg(test)]
#[path = "strip_tests.rs"]
mod tests;
