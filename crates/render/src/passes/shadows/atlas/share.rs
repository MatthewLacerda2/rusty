//! How the atlas is shared: every light gets a shadow before any gets a sharp one.

use super::alloc::{cells, ATLAS_CELLS};
use super::hysteresis::BAND;
use super::plan::MIN_TILE;

#[derive(Clone, Copy, Debug)]
pub(super) struct Claim {
    pub importance: f32,
    pub faces: u32,
    /// The largest size it may get.
    pub settled: u32,
    /// The size it held, so a plan that still fits is kept as it is; `settled` for a new light.
    pub start: u32,
    pub holds_tiles: bool,
}

/// `None` for a dropped claim. `claims` go most important first; `idle` is the
/// cells out-of-view lights still hold, which no light grows into.
pub(super) fn share(claims: &[Claim], idle: u32) -> Vec<Option<u32>> {
    let mut sizes = admit(claims);
    let mut used: u32 = (claims.iter().zip(&sizes))
        .filter_map(|(c, s)| s.map(|s| c.faces * cells(s)))
        .sum();
    for (c, size) in claims.iter().zip(&mut sizes).rev() {
        let Some(size) = size else { continue };
        while used > ATLAS_CELLS && *size > MIN_TILE {
            used -= c.faces * (cells(*size) - cells(*size / 2));
            *size /= 2;
        }
    }
    for (c, size) in claims.iter().zip(&mut sizes) {
        let Some(size) = size else { continue };
        while *size < c.settled {
            let more = c.faces * (cells(*size * 2) - cells(*size));
            if used + idle + more > ATLAS_CELLS {
                break;
            }
            used += more;
            *size *= 2;
        }
    }
    sizes
}

/// Drops what does not fit even at the smallest size. A light that holds tiles outranks a new one
/// up to `BAND` more important, so two alike never take turns.
fn admit(claims: &[Claim]) -> Vec<Option<u32>> {
    let rank = |i: usize| {
        let c = &claims[i];
        c.importance * if c.holds_tiles { 1.0 + BAND } else { 1.0 }
    };
    let mut order: Vec<usize> = (0..claims.len()).collect();
    order.sort_by(|&a, &b| rank(b).total_cmp(&rank(a)));
    let mut sizes = vec![None; claims.len()];
    let mut free = ATLAS_CELLS;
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
