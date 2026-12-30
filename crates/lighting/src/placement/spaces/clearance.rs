use std::sync::atomic::{AtomicU16, Ordering::Relaxed};

use super::air::{Air, CELLS, MOST, OPEN, SIDE, SKY, STEPS};
use super::NEAR;

const FAR: f32 = 1.0e12;

/// Writes each cell's distance to the nearest solid, a rise counted `tall` times.
pub(super) fn measure(air: &Air, tall: f32) {
    let layers: Vec<usize> = (0..air.layers())
        .filter(|&l| !air.layer(l).is_empty())
        .collect();
    super::share(layers, |by| layer(air, by, tall));
    super::share((0..air.columns.frame.dims[2]).collect(), |z| {
        under_sky(air, z)
    });
}

/// Under the sky the air over a column's widest cell is that cell's: a street is as wide up
/// to the top of its walls, though the wall across may end sooner.
fn under_sky(air: &Air, z: usize) {
    let nx = air.columns.frame.dims[0];
    for x in 0..nx {
        let c = z * nx + x;
        let Some(&(_, top)) = air.columns.runs(c).last() else {
            continue;
        };
        let mut most = 0;
        for y in top as usize + 1.. {
            let Some(cell) = air.cell([x, y, z].map(|v| v as i32)) else {
                break;
            };
            if !air.encloses(c, y) {
                break;
            }
            let own = air.clearance(cell);
            if own <= most {
                air.clear[cell].store(most | SKY, Relaxed);
            }
            most = most.max(own);
        }
    }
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
            let runs = air.columns.runs(c);
            let k = runs.partition_point(|r| (r.1 as usize) < y);
            let over = runs
                .get(k)
                .map_or(FAR, |r| (r.0 as f32 - y as f32).max(0.0));
            let under = k
                .checked_sub(1)
                .map_or(FAR, |k| y as f32 - runs[k].1 as f32);
            let up = over.min(under) * tall;
            *to = (up * up).min(FAR);
        }
        for (z, row) in sheet.chunks(nx).enumerate() {
            hull.lower(row);
            hull.read(|x, v| turned[x * nz + z] = v);
        }
        for (x, row) in turned.chunks(nz).enumerate() {
            hull.lower(row);
            hull.read(|z, v| sheet[z * nx + x] = v);
        }
        for block in blocks.clone() {
            let [x0, _, z0] = air.corner(block);
            for z in z0..(z0 + SIDE).min(nz) {
                for x in x0..(x0 + SIDE).min(nx) {
                    let (c, d) = (z * nx + x, sheet[z * nx + x]);
                    let cell = block * CELLS + (y % SIDE * SIDE + z % SIDE) * SIDE + x % SIDE;
                    let to: &AtomicU16 = &air.clear[cell];
                    let floor = air.columns.runs(c).first().map_or(u32::MAX, |r| r.0);
                    // From centre to centre, less half a solid cell.
                    let d = d.sqrt() - 0.5;
                    let steps = ((d * STEPS).round() as i64).clamp(0, i64::from(MOST)) as u16;
                    to.store(
                        match (d > 0.0 && y as u32 > floor, air.encloses(c, y)) {
                            (true, true) => steps.max(1),
                            (true, false) if kept(cell, d) => steps.max(1) | OPEN,
                            _ => 0,
                        },
                        Relaxed,
                    );
                }
            }
        }
    }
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
