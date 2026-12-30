use glam::Vec3;

use super::air::{Air, STEPS};
use super::cut::NONE;
use rusty_core::collections::Map;

/// Where one space gives onto another: a doorway, an arch, the mouth of a street.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Opening {
    /// The lower first.
    pub spaces: [usize; 2],
    /// In its air, as near its middle as there is any.
    pub middle: Vec3,
    /// Metres between its sides, at the widest.
    pub width: f32,
}

/// Two doors between the same rooms are two openings.
pub(super) fn between(air: &Air, label: &[u32]) -> Vec<Opening> {
    let mut faces: Vec<(u32, u32, u32)> = Vec::new();
    for (cell, &own) in label.iter().enumerate().filter(|l| *l.1 != NONE) {
        for n in air.beside(cell).into_iter().flatten() {
            if label[n] != NONE && label[n] > own {
                faces.push((own, label[n], cell as u32));
            }
        }
    }
    faces.sort_unstable();
    faces.dedup();
    let mut out = Vec::new();
    for pair in faces.chunk_by(|a, b| (a.0, a.1) == (b.0, b.1)) {
        let of = [pair[0].0 as usize, pair[0].1 as usize];
        for one in joined(air, pair) {
            let one = opening(air, of, &one);
            // The grid cannot tell a narrower one from a corner two spaces share.
            if one.width >= 2.0 * air.columns.frame.cell {
                out.push(one);
            }
        }
    }
    out
}

/// The cells that touch, corners too, together.
fn joined(air: &Air, pair: &[(u32, u32, u32)]) -> Vec<Vec<usize>> {
    let mut left: Map<usize, bool> = pair.iter().map(|f| (f.2 as usize, true)).collect();
    let mut out = Vec::new();
    for &(_, _, start) in pair {
        let mut open = vec![start as usize];
        let mut one = Vec::new();
        while let Some(cell) = open.pop() {
            if !left.get_mut(&cell).is_some_and(std::mem::take) {
                continue;
            }
            one.push(cell);
            let at = air.place(cell).map(|v| v as i32);
            let near = (0..27).map(|k| super::flat::toward(k));
            open.extend(near.filter_map(|by| air.cell([0, 1, 2].map(|a| at[a] + by[a]))));
        }
        if !one.is_empty() {
            one.sort_unstable();
            out.push(one);
        }
    }
    out
}

fn opening(air: &Air, spaces: [usize; 2], cells: &[usize]) -> Opening {
    let sum = cells.iter().fold(Vec3::ZERO, |s, &c| s + air.centre(c));
    let mean = sum / cells.len() as f32;
    let middle = (cells.iter().map(|&c| air.centre(c)))
        .min_by(|a, b| a.distance(mean).total_cmp(&b.distance(mean)));
    let clear = cells.iter().map(|&c| air.clearance(c)).max();
    Opening {
        spaces,
        middle: middle.unwrap_or(mean),
        width: f32::from(clear.unwrap_or(0)) / STEPS * 2.0 * air.columns.frame.cell,
    }
}
