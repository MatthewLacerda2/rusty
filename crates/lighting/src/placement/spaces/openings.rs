use std::sync::Mutex;

use glam::{Vec2, Vec3, Vec3Swizzles};

use super::air::{Air, CELLS};
use super::cut::NONE;
use super::space::middle;
use rusty_core::collections::Map;

/// Where one space gives onto another: a doorway, an arch, the mouth of a street.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Opening {
    /// The lower first.
    pub spaces: [usize; 2],
    /// In its air, as near its middle as there is any.
    pub middle: Vec3,
    /// Metres between its sides, seen from above, at the widest.
    pub width: f32,
}

/// Directions a width is measured in: the widest is at most 0.2% wider.
const TURNS: usize = 32;

/// Each with its cells of the lower space. Two doors between the same rooms are two.
/// `least`: a clearance, in steps.
pub(super) fn between(air: &Air, label: &[u32], least: f32) -> Vec<(Opening, Vec<usize>)> {
    let all = Mutex::new(Vec::new());
    let blocks = label.chunks(CELLS).enumerate();
    super::share(blocks.collect(), |(block, own): (usize, &[u32])| {
        let mut faces: Vec<(u32, u32, u32)> = Vec::new();
        for (k, &own) in own.iter().enumerate().filter(|l| *l.1 != NONE) {
            let cell = block * CELLS + k;
            for n in air.beside(cell).into_iter().flatten() {
                if label[n] != NONE && label[n] > own {
                    faces.push((own, label[n], cell as u32));
                }
            }
        }
        faces.sort_unstable();
        faces.dedup();
        all.lock()
            .unwrap_or_else(|e| e.into_inner())
            .append(&mut faces);
    });
    let mut faces = all.into_inner().unwrap_or_else(|e| e.into_inner());
    // Merges the sorted parts.
    faces.sort();
    let mut out = Vec::new();
    for pair in faces.chunk_by(|a, b| (a.0, a.1) == (b.0, b.1)) {
        let of = [pair[0].0 as usize, pair[0].1 as usize];
        let cells: Vec<usize> = pair.iter().map(|f| f.2 as usize).collect();
        for one in joined(air, &cells) {
            if one.iter().any(|&c| f32::from(air.clearance(c)) >= least) {
                let opening = Opening {
                    spaces: of,
                    middle: middle(air, &one),
                    width: width(air, &one),
                };
                out.push((opening, one));
            }
        }
    }
    out
}

/// The cells that touch, corners too, together.
pub(super) fn joined(air: &Air, cells: &[usize]) -> Vec<Vec<usize>> {
    let mut left: Map<usize, bool> = cells.iter().map(|&c| (c, true)).collect();
    let mut out = Vec::new();
    for &start in cells {
        let mut open = vec![start];
        let mut one = Vec::new();
        while let Some(cell) = open.pop() {
            if !left.get_mut(&cell).is_some_and(std::mem::take) {
                continue;
            }
            one.push(cell);
            let at = air.place(cell).map(|v| v as i32);
            let near = (0..27).map(super::flat::toward);
            open.extend(near.filter_map(|by| air.cell([0, 1, 2].map(|a| at[a] + by[a]))));
        }
        if !one.is_empty() {
            one.sort_unstable();
            out.push(one);
        }
    }
    out
}

fn width(air: &Air, cells: &[usize]) -> f32 {
    let along = |k: usize| {
        let way = Vec2::from_angle(std::f32::consts::PI * k as f32 / TURNS as f32);
        let on = cells.iter().map(|&c| air.centre(c).xz().dot(way));
        let (lo, hi) = on.fold((f32::MAX, f32::MIN), |(lo, hi), v| (lo.min(v), hi.max(v)));
        hi - lo
    };
    // From the outer side of a cell to that of another.
    (0..TURNS).map(along).fold(0.0, f32::max) + air.columns.frame.cell
}
