//! A link leaving a tile in the file: kind `u8` (1 drop, 2 jump), start and end `f32`s, its two
//! ends (cell `i32`s, layer `u32`), bidirectional `u8`, cost override `f32`, area `u8`.

use glam::Vec3;

use super::bytes::{put, putf, Reader};
use crate::{LinkEnd, OffMeshLink, OffMeshLinkKind, TileKey, WALKABLE_AREA};

pub(super) fn encode(out: &mut Vec<u8>, l: &OffMeshLink) {
    out.push(kind_byte(l.kind));
    (l.start.to_array().iter().chain(&l.end.to_array())).for_each(|&v| putf(out, v));
    for e in [l.from, l.to] {
        out.extend(e.gx.to_le_bytes());
        out.extend(e.gz.to_le_bytes());
        put(out, e.layer);
    }
    out.push(u8::from(l.bidirectional));
    putf(out, l.cost_override);
    out.push(l.area);
}

pub(super) fn decode(r: &mut Reader, key: TileKey, side: i32) -> Result<Vec<OffMeshLink>, String> {
    let count = r.u32()?;
    let mut out = Vec::with_capacity((count as usize).min(r.0.len() / 55));
    for _ in 0..count {
        let kind = match r.take(1)?[0] {
            1 => OffMeshLinkKind::Drop,
            2 => OffMeshLinkKind::Jump,
            other => return Err(format!("link kind {other}")),
        };
        let start = Vec3::new(r.f32()?, r.f32()?, r.f32()?);
        let end = Vec3::new(r.f32()?, r.f32()?, r.f32()?);
        let mut end_of = || -> Result<LinkEnd, String> {
            let gx = i32::from_le_bytes(r.array()?);
            let gz = i32::from_le_bytes(r.array()?);
            let layer = r.u32()?;
            Ok(LinkEnd { gx, gz, layer })
        };
        let (from, to) = (end_of()?, end_of()?);
        let bidirectional = match r.take(1)?[0] {
            0 => false,
            1 => true,
            other => return Err(format!("bidirectional flag {other}")),
        };
        let cost_override = r.f32()?;
        let area = r.take(1)?[0];
        let finite = start.is_finite() && end.is_finite() && cost_override.is_finite();
        let home = (from.gx.div_euclid(side), from.gz.div_euclid(side)) == key;
        if !finite || !home || area != WALKABLE_AREA {
            return Err("a link out of range".into());
        }
        out.push(OffMeshLink {
            kind,
            start,
            end,
            from,
            to,
            bidirectional,
            cost_override,
            area,
            owner: None,
        });
    }
    Ok(out)
}

fn kind_byte(kind: OffMeshLinkKind) -> u8 {
    match kind {
        OffMeshLinkKind::Manual => 0,
        OffMeshLinkKind::Drop => 1,
        OffMeshLinkKind::Jump => 2,
    }
}
