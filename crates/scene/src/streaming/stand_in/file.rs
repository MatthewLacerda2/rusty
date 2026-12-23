//! Little-endian: `RHLO`, then `u32`s (version, vertices, indices, atlas edge, atlas levels),
//! the vertices, the indices, and the atlas's BC6H levels largest first, whose lengths the edge
//! gives.

use glam::{Vec2, Vec3};
use rusty_asset::lightmap_page::{Page, PageFormat};

use super::{check_counts, check_shape, StandIn, StandInVertex};

const MAGIC: &[u8; 4] = b"RHLO";
pub const VERSION: u32 = 1;
pub(super) const VERTEX_BYTES: usize = 32;
pub(super) const INDEX_BYTES: usize = 4;

impl StandIn {
    pub fn encode(&self) -> Vec<u8> {
        let mut out = MAGIC.to_vec();
        let (vertices, indices) = (self.vertices.len(), self.indices.len());
        // `new` bounds every count well inside a `u32`.
        let counts = [vertices as u32, indices as u32];
        let shape = [self.atlas.edge, self.atlas.levels.len() as u32];
        for word in [VERSION].into_iter().chain(counts).chain(shape) {
            out.extend(word.to_le_bytes());
        }
        out.reserve(vertices * VERTEX_BYTES + indices * INDEX_BYTES + self.atlas.gpu_bytes());
        for v in &self.vertices {
            let (p, n) = (v.position, v.normal);
            for f in [p.x, p.y, p.z, n.x, n.y, n.z, v.uv.x, v.uv.y] {
                out.extend(f.to_le_bytes());
            }
        }
        for index in &self.indices {
            out.extend(index.to_le_bytes());
        }
        for level in &self.atlas.levels {
            out.extend_from_slice(level);
        }
        out
    }

    /// Nothing is reserved for a count the file is too short for.
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        let mut rest = bytes;
        if take(&mut rest, MAGIC.len())? != MAGIC {
            return Err("not a stand-in file".into());
        }
        let version = word(&mut rest)?;
        if version != VERSION {
            return Err(format!(
                "stand-in version {version}, this engine reads {VERSION}: bake it again"
            ));
        }
        let (vertices, indices) = (word(&mut rest)? as usize, word(&mut rest)? as usize);
        check_counts(vertices, indices)?;
        let (edge, levels) = (word(&mut rest)?, word(&mut rest)?);
        check_shape(edge, levels as usize)?;
        let vertices = take(&mut rest, vertices * VERTEX_BYTES)?;
        let indices = take(&mut rest, indices * INDEX_BYTES)?;
        let format = PageFormat::Bc6h;
        let levels = (0..levels)
            .map(|l| take(&mut rest, format.level_len(edge >> l)).map(<[u8]>::to_vec))
            .collect::<Result<_, _>>()?;
        if !rest.is_empty() {
            return Err(format!("{} trailing bytes", rest.len()));
        }
        Self::new(
            vertices.chunks_exact(VERTEX_BYTES).map(vertex).collect(),
            indices.chunks_exact(INDEX_BYTES).map(le_u32).collect(),
            Page {
                format,
                edge,
                levels,
            },
        )
    }
}

fn take<'a>(rest: &mut &'a [u8], n: usize) -> Result<&'a [u8], String> {
    let (head, tail) = rest.split_at_checked(n).ok_or("truncated")?;
    *rest = tail;
    Ok(head)
}

fn word(rest: &mut &[u8]) -> Result<u32, String> {
    take(rest, 4).map(le_u32)
}

fn le_u32(bytes: &[u8]) -> u32 {
    u32::from_le_bytes(bytes.try_into().expect("four bytes"))
}

fn vertex(bytes: &[u8]) -> StandInVertex {
    let f = |i: usize| f32::from_bits(le_u32(&bytes[4 * i..4 * i + 4]));
    StandInVertex {
        position: Vec3::new(f(0), f(1), f(2)),
        normal: Vec3::new(f(3), f(4), f(5)),
        uv: Vec2::new(f(6), f(7)),
    }
}
