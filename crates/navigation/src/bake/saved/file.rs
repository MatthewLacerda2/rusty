//! Little-endian: `RNAV`, format `u32`, fingerprint `u64`, bounds and spacing `f32`, tile side
//! `u32`, then the tiles: key `i32`s, fingerprint, the links leaving it (`links.rs`), and its
//! polygons (`polys.rs`). No span is saved: a tile the scene changed since is rebuilt from the
//! colliders. A truncated, NaN or inconsistent file is refused whole.

use super::bytes::{put, putf, Reader};
use crate::polymesh::TilePolyMesh;

use super::super::super::grid::MAX_TILE_SIDE;
use super::super::super::{OffMeshLink, TileKey};

const MAGIC: &[u8; 4] = b"RNAV";
pub(super) const FORMAT: u32 = 5;
const MAX_TILE_CELLS: u64 = (MAX_TILE_SIDE as u64) * (MAX_TILE_SIDE as u64);

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Shape {
    pub bounds: [f32; 4],
    pub spacing: f32,
    pub side: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct SavedTile {
    pub key: TileKey,
    pub fingerprint: u64,
    pub links: Vec<OffMeshLink>,
    pub polys: TilePolyMesh,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Saved {
    pub fingerprint: u64,
    pub shape: Shape,
    pub tiles: Vec<SavedTile>,
}

pub(super) fn encode(s: &Saved) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(MAGIC);
    put(&mut out, FORMAT);
    out.extend(s.fingerprint.to_le_bytes());
    s.shape.bounds.iter().for_each(|&f| putf(&mut out, f));
    putf(&mut out, s.shape.spacing);
    put(&mut out, s.shape.side);
    put(&mut out, s.tiles.len() as u32);
    for t in &s.tiles {
        out.extend(t.key.0.to_le_bytes());
        out.extend(t.key.1.to_le_bytes());
        out.extend(t.fingerprint.to_le_bytes());
        put(&mut out, t.links.len() as u32);
        t.links
            .iter()
            .for_each(|l| super::links::encode(&mut out, l));
        super::polys::encode(&mut out, &t.polys);
    }
    out
}

fn header(r: &mut Reader) -> Result<(u64, Shape), String> {
    if r.take(4)? != MAGIC {
        return Err("not a navmesh file".into());
    }
    let format = r.u32()?;
    if format != FORMAT {
        return Err(format!("format {format}, this engine reads {FORMAT}"));
    }
    let fingerprint = u64::from_le_bytes(r.array()?);
    let bounds = [r.f32()?, r.f32()?, r.f32()?, r.f32()?];
    let shape = Shape {
        bounds,
        spacing: r.f32()?,
        side: r.u32()?,
    };
    let cells = u64::from(shape.side) * u64::from(shape.side);
    let finite = bounds.iter().all(|b| b.is_finite()) && shape.spacing.is_finite();
    if !finite || shape.spacing <= 0.0 || cells == 0 || cells > MAX_TILE_CELLS {
        return Err("grid out of range".into());
    }
    Ok((fingerprint, shape))
}

pub(super) fn decode(bytes: &[u8]) -> Result<Saved, String> {
    let mut r = Reader(bytes);
    let (fingerprint, shape) = header(&mut r)?;
    let count = r.u32()?;
    let mut tiles: Vec<SavedTile> = Vec::with_capacity((count as usize).min(r.0.len() / 28));
    for _ in 0..count {
        let key = (
            i32::from_le_bytes(r.array()?),
            i32::from_le_bytes(r.array()?),
        );
        if tiles.last().is_some_and(|t| t.key >= key) {
            return Err("tiles out of order".into());
        }
        let fingerprint = u64::from_le_bytes(r.array()?);
        let links = super::links::decode(&mut r, key, shape.side as i32)?;
        let polys = super::polys::decode(&mut r, key, shape.side as i32, shape.spacing)?;
        tiles.push(SavedTile {
            key,
            fingerprint,
            links,
            polys,
        });
    }
    if !r.0.is_empty() {
        return Err("trailing bytes".into());
    }
    Ok(Saved {
        fingerprint,
        shape,
        tiles,
    })
}

/// The offset of the first saved polygon vertex's height.
pub(super) fn first_vertex_height(bytes: &[u8]) -> Option<usize> {
    let mut r = Reader(bytes);
    r.take(36).ok()?;
    let side = r.u32().ok()?;
    for _ in 0..r.u32().ok()? {
        let key = (
            i32::from_le_bytes(r.array().ok()?),
            i32::from_le_bytes(r.array().ok()?),
        );
        r.take(8).ok()?;
        super::links::decode(&mut r, key, side as i32).ok()?;
        let count = u32::from_le_bytes(r.0.get(..4)?.try_into().ok()?);
        if count > 0 {
            return Some(bytes.len() - r.0.len() + 8);
        }
        super::polys::decode(&mut r, key, side as i32, 1.0).ok()?;
    }
    None
}
