//! Little-endian, read whole: the magic, then `u32`s (version, vertex count, index count,
//! atlas edge, atlas levels, atlas pages), the vertices, the indices and each page's levels.
//! The counts give the file's exact length, so nothing is reserved for a count it cannot hold.

use glam::{Vec2, Vec3};

use super::atlas::check_shape;
use super::{Atlas, StandIn, StandInVertex};

const MAGIC: &[u8; 4] = b"RHLD";
const VERSION: u32 = 1;
const HEADER_LEN: usize = 28;
/// Position, normal and uv, each value an `f32`.
const VERTEX_LEN: usize = 32;

pub(super) fn encode(s: &StandIn) -> Vec<u8> {
    let (vertices, indices, atlas) = (s.vertices(), s.indices(), s.atlas());
    let body = vertices.len() * VERTEX_LEN + indices.len() * 4 + atlas.gpu_bytes();
    let mut out = Vec::with_capacity(HEADER_LEN + body);
    out.extend_from_slice(MAGIC);
    let head = [
        VERSION,
        vertices.len() as u32,
        indices.len() as u32,
        atlas.edge,
        atlas.base.len() as u32,
        atlas.pages().count() as u32,
    ];
    out.extend(head.iter().flat_map(|w| w.to_le_bytes()));
    for v in vertices {
        let (p, n, uv) = (v.position, v.normal, v.uv);
        let row = [p.x, p.y, p.z, n.x, n.y, n.z, uv.x, uv.y];
        out.extend(row.iter().flat_map(|f| f.to_le_bytes()));
    }
    out.extend(indices.iter().flat_map(|i| i.to_le_bytes()));
    let levels = atlas.pages().flatten();
    levels.for_each(|l| out.extend_from_slice(l));
    out
}

pub(super) fn decode(bytes: &[u8]) -> Result<StandIn, String> {
    if !bytes.starts_with(MAGIC) {
        return Err("not a stand-in file".into());
    }
    let (head, body) = bytes.split_at_checked(HEADER_LEN).ok_or("truncated")?;
    let [_, version, vertices, indices, edge, levels, pages] = words::<7>(head);
    if version != VERSION {
        return Err(format!(
            "version {version}, and this build reads {VERSION}: bake the stand-ins again"
        ));
    }
    check_shape(edge, levels as usize)?;
    if !(1..=2).contains(&pages) {
        return Err(format!(
            "{pages} atlas pages: base colour, then emission or none"
        ));
    }
    let level_len = |l: u32| Atlas::level_len(edge >> l);
    let vertex_bytes = u64::from(vertices) * VERTEX_LEN as u64;
    let index_bytes = u64::from(indices) * 4;
    let page_bytes = (0..levels).map(level_len).sum::<usize>() as u64;
    let want = vertex_bytes + index_bytes + page_bytes * u64::from(pages);
    if body.len() as u64 != want {
        return Err(format!(
            "its counts need {want} bytes after the header and it holds {}",
            body.len()
        ));
    }
    let (vertices, rest) = body.split_at(vertex_bytes as usize);
    let (indices, mut texels) = rest.split_at(index_bytes as usize);
    let mut page = || -> Vec<Vec<u8>> {
        let level = |l| {
            let (level, rest) = texels.split_at(level_len(l));
            texels = rest;
            level.to_vec()
        };
        (0..levels).map(level).collect()
    };
    let atlas = Atlas {
        edge,
        base: page(),
        emission: (pages == 2).then(page),
    };
    StandIn::new(
        vertices.chunks_exact(VERTEX_LEN).map(vertex).collect(),
        indices.chunks_exact(4).map(|i| words::<1>(i)[0]).collect(),
        atlas,
    )
}

fn vertex(row: &[u8]) -> StandInVertex {
    let [px, py, pz, nx, ny, nz, u, v] = words::<8>(row).map(f32::from_bits);
    StandInVertex {
        position: Vec3::new(px, py, pz),
        normal: Vec3::new(nx, ny, nz),
        uv: Vec2::new(u, v),
    }
}

/// `bytes` holds at least `N` words.
fn words<const N: usize>(bytes: &[u8]) -> [u32; N] {
    std::array::from_fn(|i| {
        let at = i * 4;
        u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
    })
}
