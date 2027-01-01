//! What the GPU holds of a [`Vertex`]; `forward/vertex.wgsl` and `skin.wgsl` decode it.

use glam::{Vec2, Vec3};
use rusty_components::mesh::Vertex;

pub(super) const POSITION_BYTES: u64 = 12;
pub(super) const SURFACE_BYTES: u64 = 28;

const POSITION: [wgpu::VertexAttribute; 1] = wgpu::vertex_attr_array![0 => Float32x3];

/// Lightmap UVs stay floats: an authored `TEXCOORD_1` is used as it is, past 0..1 too.
const SURFACE: [wgpu::VertexAttribute; 5] = wgpu::vertex_attr_array![
    1 => Snorm16x2,
    2 => Unorm10_10_10_2,
    3 => Float32x2,
    4 => Float32x2,
    5 => Unorm8x4,
];

const LINE: [wgpu::VertexAttribute; 2] = [
    wgpu::VertexAttribute {
        format: wgpu::VertexFormat::Float32x3,
        offset: std::mem::offset_of!(Vertex, position) as u64,
        shader_location: 0,
    },
    wgpu::VertexAttribute {
        format: wgpu::VertexFormat::Float32x4,
        offset: std::mem::offset_of!(Vertex, tangent) as u64,
        shader_location: 1,
    },
];

const fn layout(
    array_stride: u64,
    attributes: &'static [wgpu::VertexAttribute],
) -> Option<wgpu::VertexBufferLayout<'static>> {
    Some(wgpu::VertexBufferLayout {
        array_stride,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes,
    })
}

/// The position alone.
pub(crate) const POSITIONS: [Option<wgpu::VertexBufferLayout<'static>>; 1] =
    [layout(POSITION_BYTES, &POSITION)];

pub(crate) const VERTICES: [Option<wgpu::VertexBufferLayout<'static>>; 2] = [
    layout(POSITION_BYTES, &POSITION),
    layout(SURFACE_BYTES, &SURFACE),
];

/// The whole [`Vertex`], its tangent the colour.
pub(crate) const LINES: [Option<wgpu::VertexBufferLayout<'static>>; 1] =
    [layout(std::mem::size_of::<Vertex>() as u64, &LINE)];

/// Every position, then every surface.
pub(super) fn vertices(vertices: &[Vertex]) -> Vec<u32> {
    let words = (POSITION_BYTES + SURFACE_BYTES) as usize / 4;
    let mut out = Vec::with_capacity(vertices.len() * words);
    for v in vertices {
        out.extend(v.position.map(f32::to_bits));
    }
    for v in vertices {
        let [x, y] = octahedral(Vec3::from_array(v.normal)).map(snorm16);
        out.extend([pair(x as u16, y as u16), tangent(v.tangent)]);
        out.extend(v.tex_coords.map(f32::to_bits));
        out.extend(v.lightmap_uv.map(f32::to_bits));
        out.push(u32::from_le_bytes(v.color));
    }
    out
}

/// A row a vertex; `None` when each rides its joint 0 whole, as `posed` has it.
pub(super) fn skins(vertices: &[Vertex]) -> Option<Vec<[u32; 4]>> {
    let rigid = |v: &Vertex| v.joint_indices == [0; 4] && v.joint_weights == [1.0, 0.0, 0.0, 0.0];
    if vertices.iter().all(rigid) {
        return None;
    }
    let row = |v: &Vertex| {
        // glTF's widest joint index is 16 bits.
        let [a, b, c, d] = v.joint_indices.map(|j| j.min(u16::MAX.into()) as u16);
        let [x, y, z, w] = weights(v.joint_weights);
        [pair(a, b), pair(c, d), pair(x, y), pair(z, w)]
    };
    Some(vertices.iter().map(row).collect())
}

fn pair(low: u16, high: u16) -> u32 {
    u32::from(low) | u32::from(high) << 16
}

fn snorm16(x: f32) -> i16 {
    (x.clamp(-1.0, 1.0) * f32::from(i16::MAX)).round() as i16
}

/// A normal with no direction (zero, NaN) packs as +Z.
fn octahedral(n: Vec3) -> [f32; 2] {
    let n = n.normalize_or(Vec3::Z);
    let n = n / (n.x.abs() + n.y.abs() + n.z.abs());
    let e = Vec2::new(n.x, n.y);
    if n.z >= 0.0 {
        return e.to_array();
    }
    ((1.0 - Vec2::new(e.y, e.x).abs()) * e.signum()).to_array()
}

/// 511 is the zero, so an axis comes back exact.
fn tangent([x, y, z, w]: [f32; 4]) -> u32 {
    let t = Vec3::new(x, y, z).normalize_or(Vec3::X);
    let [x, y, z] = t.to_array().map(|c| (c * 511.0 + 511.0).round() as u32);
    x | y << 10 | z << 20 | if w < 0.0 { 0 } else { 3 << 30 }
}

/// The largest takes what rounding left, so a sum of 1 stays 1.
fn weights(w: [f32; 4]) -> [u16; 4] {
    const ONE: f32 = u16::MAX as f32;
    let mut packed = w.map(|w| (w.clamp(0.0, 1.0) * ONE).round() as u16);
    let sum: f32 = w.iter().sum();
    if (sum - 1.0).abs() < 1e-3 {
        let rest = i32::from(u16::MAX) - packed.iter().map(|&p| i32::from(p)).sum::<i32>();
        let largest = packed.iter_mut().max().expect("four");
        *largest = (i32::from(*largest) + rest).clamp(0, u16::MAX.into()) as u16;
    }
    packed
}

#[cfg(test)]
#[path = "pack_tests.rs"]
pub(super) mod tests;
