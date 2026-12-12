//! Recast's `walkContour`. A corner's height reads the spans joined to the walker around it,
//! the same set from either side of a tile border.

use super::compact::{linked, Compact, Con, DX, DZ};
use crate::{NavigationGraph, SpanRef};

pub(super) const EDGE: u32 = 0x8000_0000;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct RawVert {
    pub x: i32,
    pub z: i32,
    pub y: f32,
    /// The code of the edge ending here: `0` a wall, a region, or [`EDGE`] plus a side.
    pub nei: u32,
}

pub(super) fn code(c: &Compact, reg: &[u32], i: usize, d: usize) -> u32 {
    match c.spans[i].con[d] {
        Con::Inner(a) => reg[a as usize],
        Con::Edge => EDGE + d as u32,
        Con::None => 0,
    }
}

pub(super) fn walk_all(g: &NavigationGraph, c: &Compact, reg: &[u32]) -> Vec<(u32, Vec<RawVert>)> {
    let mut flags: Vec<u8> = (0..c.spans.len())
        .map(|i| {
            let open = |d: usize| reg[i] != 0 && code(c, reg, i, d) != reg[i];
            (0..4).fold(0u8, |f, d| f | u8::from(open(d)) << d)
        })
        .collect();
    let mut out = Vec::new();
    for i in 0..c.spans.len() {
        if flags[i] != 0 {
            out.push((reg[i], walk(g, c, reg, &mut flags, i)));
        }
    }
    out
}

fn walk(
    g: &NavigationGraph,
    c: &Compact,
    reg: &[u32],
    flags: &mut [u8],
    start: usize,
) -> Vec<RawVert> {
    let mut i = start;
    let mut dir = flags[i].trailing_zeros() as usize;
    let start_dir = dir;
    let (mut lx, mut lz) = c.cell(i);
    let mut out = Vec::new();
    for _ in 0..(c.spans.len() * 4 + 16) {
        if flags[i] & (1 << dir) != 0 {
            let (px, pz) = match dir {
                0 => (lx, lz + 1),
                1 => (lx + 1, lz + 1),
                2 => (lx + 1, lz),
                _ => (lx, lz),
            };
            let y = corner_height(g, c.spans[i].span, dir);
            let nei = code(c, reg, i, dir);
            out.push(RawVert {
                x: px,
                z: pz,
                y,
                nei,
            });
            flags[i] &= !(1 << dir);
            dir = (dir + 1) & 3;
        } else {
            let Con::Inner(n) = c.spans[i].con[dir] else {
                break;
            };
            i = n as usize;
            (lx, lz) = (lx + DX[dir], lz + DZ[dir]);
            dir = (dir + 3) & 3;
        }
        if i == start && dir == start_dir {
            break;
        }
    }
    out
}

fn corner_height(g: &NavigationGraph, s: SpanRef, d: usize) -> f32 {
    let d1 = (d + 1) & 3;
    let cells = [
        (s.gx, s.gz),
        (s.gx + DX[d], s.gz + DZ[d]),
        (s.gx + DX[d1], s.gz + DZ[d1]),
        (s.gx + DX[d] + DX[d1], s.gz + DZ[d] + DZ[d1]),
    ];
    let half = 0.5 * g.grid_spacing;
    let c = g.cell_center(s.gx, s.gz);
    let (x, z) = (
        c.x + half * (DX[d] + DX[d1]) as f32,
        c.z + half * (DZ[d] + DZ[d1]) as f32,
    );
    let mut group = vec![s];
    let mut k = 0;
    while k < group.len() {
        let m = group[k];
        for dir in 0..4 {
            let next = (m.gx + DX[dir], m.gz + DZ[dir]);
            if !cells.contains(&next) {
                continue;
            }
            if let Some(n) = linked(g, m, dir) {
                if !group.contains(&n) {
                    group.push(n);
                }
            }
        }
        k += 1;
    }
    group
        .iter()
        .map(|&m| g.surface_y(m, x, z))
        .fold(f32::NEG_INFINITY, f32::max)
}
