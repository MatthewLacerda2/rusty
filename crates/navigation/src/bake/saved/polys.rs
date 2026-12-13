//! A tile's polygons in the file: vertex count `u32`, vertices (`u16` x, z, `f32` y), polygon
//! count, polygons (vertex count and area `u8`, vertex indices then neighbours `u16`, detail vertex
//! and triangle counts `u8`), the detail vertices (three `f32`) and triangles (three `u8`),
//! then the height cells (count `u32`; polygon `u16`, cell `u32`, top, centre, slope and floor
//! `f32`). The bounds tree is rebuilt on load. An index out of range, a NaN or a count past
//! Detour's limits is refused whole.

use super::bytes::{put, putf, Reader};
use crate::polymesh::{DetailVert, HeightCell, Poly, PolyDetail, PolyVert, TilePolyMesh};
use crate::{TileKey, MAX_AREAS, MAX_POLY_VERTS, NO_NEIGHBOUR, TILE_EDGE};

pub(super) fn encode(out: &mut Vec<u8>, m: &TilePolyMesh) {
    put(out, m.verts.len() as u32);
    for v in &m.verts {
        out.extend(v.x.to_le_bytes());
        out.extend(v.z.to_le_bytes());
        putf(out, v.y);
    }
    put(out, m.polys.len() as u32);
    for (p, d) in m.polys.iter().zip(&m.detail) {
        out.extend([p.count, p.area]);
        p.vertices()
            .iter()
            .for_each(|i| out.extend(i.to_le_bytes()));
        p.neighbours()
            .iter()
            .for_each(|i| out.extend(i.to_le_bytes()));
        out.extend([d.vert_count, d.tri_count]);
    }
    for v in &m.detail_verts {
        [v.x, v.z, v.y].iter().for_each(|&f| putf(out, f));
    }
    m.detail_tris.iter().for_each(|t| out.extend(t));
    put(out, m.heights.len() as u32);
    for h in &m.heights {
        out.extend(h.poly.to_le_bytes());
        put(out, h.cell);
        let s = &h.surface;
        [h.y, s.centre, s.slope.x, s.slope.y, s.floor]
            .iter()
            .for_each(|&f| putf(out, f));
    }
}

fn u16_of(r: &mut Reader) -> Result<u16, String> {
    r.array().map(u16::from_le_bytes)
}

fn u8_of(r: &mut Reader) -> Result<u8, String> {
    Ok(r.take(1)?[0])
}

fn bad() -> String {
    "a polygon out of range".to_string()
}

pub(super) fn decode(
    r: &mut Reader,
    key: TileKey,
    side: i32,
    spacing: f32,
) -> Result<TilePolyMesh, String> {
    let corner = |k: i32| k.checked_mul(2 * side)?.checked_sub(1);
    if corner(key.0).zip(corner(key.1)).is_none() {
        return Err(bad());
    }
    let mut m = TilePolyMesh::empty(key, side, spacing);
    verts(r, &mut m, 2 * side as u32)?;
    let polys = r.u32()? as usize;
    if polys >= TILE_EDGE as usize {
        return Err(bad());
    }
    for _ in 0..polys {
        let p = poly(r, m.verts.len(), polys)?;
        let (vert_count, tri_count) = (u8_of(r)?, u8_of(r)?);
        let last = m.detail.last().copied().unwrap_or_default();
        m.detail.push(PolyDetail {
            vert_base: last.vert_base + u32::from(last.vert_count),
            vert_count,
            tri_base: last.tri_base + u32::from(last.tri_count),
            tri_count,
        });
        m.polys.push(p);
    }
    detail(r, &mut m)?;
    heights(r, &mut m, side)?;
    m.rebuild_tree();
    Ok(m)
}

fn heights(r: &mut Reader, m: &mut TilePolyMesh, side: i32) -> Result<(), String> {
    let count = r.u32()? as usize;
    let cells = (side as u64 * side as u64) as u32;
    m.heights.reserve(count.min(r.0.len() / 26));
    for _ in 0..count {
        let (poly, cell) = (u16_of(r)?, r.u32()?);
        let f = [r.f32()?, r.f32()?, r.f32()?, r.f32()?, r.f32()?];
        let sound = f[..4].iter().all(|v| v.is_finite()) && f[4] >= 0.0;
        let after = m
            .heights
            .last()
            .is_none_or(|h| (h.poly, h.cell) < (poly, cell));
        if !sound || !after || poly as usize >= m.polys.len() || cell >= cells {
            return Err(bad());
        }
        let surface = crate::Surface {
            centre: f[1],
            slope: glam::Vec2::new(f[2], f[3]),
            floor: f[4],
        };
        m.heights.push(HeightCell {
            poly,
            cell,
            y: f[0],
            surface,
        });
    }
    Ok(())
}

fn verts(r: &mut Reader, m: &mut TilePolyMesh, lattice: u32) -> Result<(), String> {
    let count = r.u32()? as usize;
    if count > u16::MAX as usize {
        return Err(bad());
    }
    for _ in 0..count {
        let (x, z, y) = (u16_of(r)?, u16_of(r)?, r.f32()?);
        if u32::from(x) > lattice || u32::from(z) > lattice || !y.is_finite() {
            return Err(bad());
        }
        m.verts.push(PolyVert { x, z, y });
    }
    Ok(())
}

fn poly(r: &mut Reader, verts: usize, polys: usize) -> Result<Poly, String> {
    let (n, area) = (u8_of(r)?, u8_of(r)?);
    if !(3..=MAX_POLY_VERTS as u8).contains(&n) || usize::from(area) >= MAX_AREAS {
        return Err(bad());
    }
    let mut p = Poly {
        verts: [0; MAX_POLY_VERTS],
        neis: [NO_NEIGHBOUR; MAX_POLY_VERTS],
        count: n,
        area,
    };
    let n = usize::from(n);
    for v in &mut p.verts[..n] {
        *v = u16_of(r)?;
    }
    for v in &mut p.neis[..n] {
        *v = u16_of(r)?;
    }
    let sound_nei = |v: u16| v == NO_NEIGHBOUR || (v as usize) < polys || v & !3 == TILE_EDGE;
    let in_range = p.vertices().iter().all(|&v| (v as usize) < verts);
    if !in_range || !p.neighbours().iter().all(|&v| sound_nei(v)) {
        return Err(bad());
    }
    Ok(p)
}

fn detail(r: &mut Reader, m: &mut TilePolyMesh) -> Result<(), String> {
    let last = m.detail.last().copied().unwrap_or_default();
    for _ in 0..last.vert_base + u32::from(last.vert_count) {
        let v = DetailVert {
            x: r.f32()?,
            z: r.f32()?,
            y: r.f32()?,
        };
        if ![v.x, v.z, v.y].iter().all(|f| f.is_finite()) {
            return Err(bad());
        }
        m.detail_verts.push(v);
    }
    for (p, d) in m.polys.iter().zip(&m.detail) {
        let limit = u16::from(p.count) + u16::from(d.vert_count);
        for _ in 0..d.tri_count {
            let t: [u8; 3] = r.array()?;
            if t.iter().any(|&i| u16::from(i) >= limit) {
                return Err(bad());
            }
            m.detail_tris.push(t);
        }
    }
    Ok(())
}
