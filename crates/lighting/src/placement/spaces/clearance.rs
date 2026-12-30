use std::sync::atomic::Ordering::Relaxed;

use super::air::{Air, CELLS, MOST, OPEN, SIDE, STEPS};
use super::NEAR;

const FAR: f32 = 1.0e12;

/// Writes each cell's distance to the nearest solid, a rise counted `tall` times.
pub(super) fn measure(air: &Air, tall: f32) {
    let layers: Vec<usize> = (0..air.layers())
        .filter(|&l| !air.layer(l).is_empty())
        .collect();
    super::share(layers, |by| layer(air, by, tall));
}

fn layer(air: &Air, by: usize, tall: f32) {
    let [nx, ny, nz] = air.columns.frame.dims;
    let blocks = air.layer(by);
    let near = NEAR / air.columns.frame.cell;
    // Stretched, the ground is not farther off.
    let kept = |cell: usize, d: f32| match tall > 1.0 {
        true => air.is_open(cell),
        false => d <= near,
    };
    let mut sheet = vec![0.0f32; nx * nz];
    let mut turned = vec![0.0f32; nx * nz];
    let mut hull = Hull::default();
    for y in by * SIDE..((by + 1) * SIDE).min(ny) {
        for (c, to) in sheet.iter_mut().enumerate() {
            *to = upright(air.columns.runs(c), y, tall);
        }
        for (z, row) in sheet.chunks(nx).enumerate() {
            hull.lower(row);
            hull.read(|x, v| turned[x * nz + z] = v);
        }
        for (x, row) in turned.chunks(nz).enumerate() {
            hull.lower(row);
            hull.read(|z, v| sheet[z * nx + x] = v);
        }
        for (block, k) in blocks
            .clone()
            .flat_map(|b| (0..SIDE * SIDE).map(move |k| (b, k)))
        {
            let [x, _, z] = air.corner(block);
            let (x, z) = (x + k % SIDE, z + k / SIDE);
            if x >= nx || z >= nz {
                continue;
            }
            let (c, cell) = (z * nx + x, block * CELLS + y % SIDE * SIDE * SIDE + k);
            let floor = air.columns.runs(c).first().map_or(u32::MAX, |r| r.0);
            // From centre to centre, less half a solid cell.
            let d = sheet[c].sqrt() - 0.5;
            let steps = ((d * STEPS).round() as i64).clamp(1, i64::from(MOST)) as u16;
            let mark = match (d > 0.0 && y as u32 > floor, air.encloses(c, y)) {
                (true, true) => steps,
                (true, false) if kept(cell, d) => steps | OPEN,
                _ => 0,
            };
            air.clear[cell].store(mark, Relaxed);
        }
    }
}

/// The square of how far the column's nearest solid is, over or under.
fn upright(runs: &[(u32, u32)], y: usize, tall: f32) -> f32 {
    let y = y as f32;
    let k = runs.partition_point(|r| (r.1 as f32) < y);
    let over = runs.get(k).map_or(FAR, |r| (r.0 as f32 - y).max(0.0));
    let under = k.checked_sub(1).map_or(FAR, |k| y - runs[k].1 as f32);
    (over.min(under) * tall).powi(2).min(FAR)
}

/// The lower hull of a parabola over each value (Felzenszwalb and Huttenlocher).
#[derive(Default)]
struct Hull {
    of: Vec<(usize, f32, f32)>,
    len: usize,
}

impl Hull {
    fn lower(&mut self, row: &[f32]) {
        self.of.clear();
        self.len = row.len();
        for (x, &v) in row.iter().enumerate().filter(|(_, &v)| v < FAR) {
            let mut from = f32::MIN;
            while let Some(&(at, own, start)) = self.of.last() {
                let (a, b) = (at as f32, x as f32);
                from = ((v - own) / (b - a) + a + b) * 0.5;
                if from > start {
                    break;
                }
                self.of.pop();
                from = f32::MIN;
            }
            self.of.push((x, v, from));
        }
    }

    fn read(&self, mut to: impl FnMut(usize, f32)) {
        let mut k = 0;
        for x in 0..self.len {
            while self.of.get(k + 1).is_some_and(|n| n.2 < x as f32) {
                k += 1;
            }
            let near = self.of.get(k);
            to(
                x,
                near.map_or(FAR, |n| n.1 + (x as f32 - n.0 as f32).powi(2)),
            );
        }
    }
}
