//! How the atlas is shared: every light gets a shadow before any gets a sharp one.

use super::alloc::cells;
use super::hysteresis::BAND;
use super::plan::MIN_TILE;

#[derive(Clone, Copy, Debug)]
pub(super) struct Claim {
    pub importance: f32,
    pub faces: u32,
    /// The largest size it may get.
    pub settled: u32,
    /// The size it held; `settled` for a new light.
    pub start: u32,
    pub holds_tiles: bool,
    /// Past `start`: room one light leaves is often the next one's to take.
    pub may_grow: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Share {
    pub size: u32,
    /// The lights in view leave it no room to grow.
    pub cramped: bool,
}

/// Shares an atlas of `room` cells; `None` for a dropped claim. `claims` go most important first;
/// no light grows into `idle`, the cells of out-of-view lights.
pub(super) fn share(claims: &[Claim], room: u32, idle: u32) -> Vec<Option<Share>> {
    let mut promised = admit(claims, room);
    halve_to_fit(claims, &mut promised, room);
    grow(claims, &mut promised, room, |c, _| c.settled);

    let mut sizes: Vec<Option<u32>> = (claims.iter().zip(&promised))
        .map(|(c, p)| p.map(|p| p.min(c.start)))
        .collect();
    grow(
        claims,
        &mut sizes,
        room.saturating_sub(idle),
        |c, i| match promised[i] {
            Some(p) if c.may_grow => p,
            _ => 0,
        },
    );
    (sizes.iter().zip(&promised))
        .map(|(size, promised)| {
            size.map(|size| Share {
                size,
                cramped: *promised == Some(size),
            })
        })
        .collect()
}

fn used(claims: &[Claim], sizes: &[Option<u32>]) -> u32 {
    (claims.iter().zip(sizes))
        .filter_map(|(c, s)| s.map(|s| c.faces * cells(s)))
        .sum()
}

fn halve_to_fit(claims: &[Claim], sizes: &mut [Option<u32>], room: u32) {
    let mut used = used(claims, sizes);
    for (c, size) in claims.iter().zip(sizes).rev() {
        let Some(size) = size else { continue };
        while used > room && *size > MIN_TILE {
            used -= c.faces * (cells(*size) - cells(*size / 2));
            *size /= 2;
        }
    }
}

fn grow(
    claims: &[Claim],
    sizes: &mut [Option<u32>],
    room: u32,
    most: impl Fn(&Claim, usize) -> u32,
) {
    let mut used = used(claims, sizes);
    for (i, (c, size)) in claims.iter().zip(sizes).enumerate() {
        let Some(size) = size else { continue };
        while *size < most(c, i) {
            let more = c.faces * (cells(*size * 2) - cells(*size));
            if used + more > room {
                break;
            }
            used += more;
            *size *= 2;
        }
    }
}

/// A light that holds tiles outranks a new one
/// up to `BAND` more important, so two alike never take turns.
fn admit(claims: &[Claim], room: u32) -> Vec<Option<u32>> {
    let rank = |i: usize| {
        let c = &claims[i];
        c.importance * if c.holds_tiles { 1.0 + BAND } else { 1.0 }
    };
    let mut order: Vec<usize> = (0..claims.len()).collect();
    order.sort_by(|&a, &b| rank(b).total_cmp(&rank(a)));
    let mut sizes = vec![None; claims.len()];
    let mut free = room;
    for i in order {
        let least = claims[i].faces * cells(MIN_TILE);
        if least <= free {
            free -= least;
            sizes[i] = Some(claims[i].start);
        }
    }
    sizes
}

#[cfg(test)]
#[path = "share_tests.rs"]
mod tests;
