//! Enough points in a zone for every cell a head can be in to see one.

use glam::Vec3;

use rusty_core::collections::Set;
use rusty_lighting::placement::spaces::Spaces;

/// Cells between two samples.
const COARSE: f32 = 4.0;
/// Metres.
const STEP: f32 = 12.0;
const ABOUT: f32 = 20.0;
/// Unseen samples a place is judged by.
const JUDGED: usize = 256;

pub(super) fn cover(spaces: &Spaces, cells: &[u32], points: &mut Vec<usize>) {
    let (origin, _) = spaces.grid();
    let wide = spaces.cell() * COARSE;
    let mut met: Set<[i32; 3]> = Set::default();
    // First a few cells of many, so a point is placed for the most it can see.
    let samples: Vec<u32> = (cells.iter().copied())
        .filter(|&c| {
            let at = (spaces.centre(c as usize) - origin) / wide;
            met.insert(at.floor().as_ivec3().to_array())
        })
        .collect();
    drop(met);
    fill(spaces, &samples, points);
    fill(spaces, cells, points);
}

/// A point, and a box it sees all of: most cells need no look along a line.
struct Eye {
    cell: usize,
    clear: [[i32; 3]; 2],
}

impl Eye {
    fn at(spaces: &Spaces, cell: usize) -> Self {
        Self {
            cell,
            clear: spaces.clear_box(cell),
        }
    }

    fn holds(&self, [x, y, z]: [i32; 3]) -> bool {
        let [lo, hi] = self.clear;
        x >= lo[0] && x <= hi[0] && y >= lo[1] && y <= hi[1] && z >= lo[2] && z <= hi[2]
    }
}

fn fill(spaces: &Spaces, cells: &[u32], points: &mut Vec<usize>) {
    let eyes = points.iter().rev().map(|&p| Eye::at(spaces, p));
    let mut eyes: Vec<Eye> = eyes.collect();
    let mut unseen: Vec<u32> = (cells.iter().copied())
        .filter(|&c| !seen(spaces, &mut eyes, c as usize))
        .collect();
    while let Some(&first) = unseen.first() {
        let best = place(spaces, &unseen, first as usize);
        points.push(best);
        let mut eye = [Eye::at(spaces, best)];
        unseen.retain(|&c| !seen(spaces, &mut eye, c as usize));
    }
}

/// The last one that saw goes first: the next cell is beside this one.
fn seen(spaces: &Spaces, eyes: &mut [Eye], cell: usize) -> bool {
    let at = spaces.place(cell);
    let by = (eyes.iter().position(|e| e.holds(at)))
        .or_else(|| eyes.iter().position(|e| spaces.sees(e.cell, cell)));
    if let Some(k) = by {
        eyes[..=k].rotate_right(1);
    }
    by.is_some()
}

/// The place that sees `cell` and the most others unseen.
fn place(spaces: &Spaces, unseen: &[u32], cell: usize) -> usize {
    let at = spaces.centre(cell);
    let near = |&&c: &&u32| spaces.centre(c as usize).distance_squared(at) < ABOUT * ABOUT;
    let near: Vec<usize> = unseen.iter().filter(near).map(|&c| c as usize).collect();
    let judged: Vec<usize> = (near.iter().copied())
        .step_by(near.len().div_ceil(JUDGED).max(1))
        .collect();
    let (mut best, mut most) = (cell, 0);
    for from in std::iter::once(cell).chain(around(spaces, cell)) {
        let sees = judged.iter().filter(|&&c| spaces.sees(from, c)).count();
        if sees > most {
            (best, most) = (from, sees);
        }
    }
    best
}

/// Cells `cell` sees, some way off in every direction.
fn around(spaces: &Spaces, cell: usize) -> impl Iterator<Item = usize> + '_ {
    let at = spaces.centre(cell);
    let ways = (0..27).filter(|&k| k != 13).map(|k| {
        let way = Vec3::new(
            (k % 3 - 1) as f32,
            (k / 9 - 1) as f32,
            (k / 3 % 3 - 1) as f32,
        );
        way.normalize()
    });
    let fars = [1.0, 0.5, 0.25, 0.1];
    ways.flat_map(move |way| fars.map(|far| at + way * far * STEP))
        .filter_map(|p| spaces.cell_at(p))
        .filter(move |&c| spaces.sees(cell, c))
}
