use std::sync::atomic::Ordering::Relaxed;

use super::air::{Air, CELLS, MOST, OPEN, SIDE, STEPS};
use super::columns::Columns;
use super::cut::NONE;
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
    let mut read = vec![false; nx];
    for block in blocks.clone() {
        let x = air.corner(block)[0];
        read[x..(x + SIDE).min(nx)].fill(true);
    }
    let mut sheets = Sheets::of(read, nz);
    for y in by * SIDE..((by + 1) * SIDE).min(ny) {
        let turned = sheets.measure(&air.columns, y, tall);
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
            let d = turned[x * nz + z].sqrt() - 0.5;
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

struct Sheets {
    read: Vec<bool>,
    nz: usize,
    sheet: Vec<f32>,
    turned: Vec<f32>,
    rows: Vec<f32>,
    hull: Hull,
}

impl Sheets {
    fn of(read: Vec<bool>, nz: usize) -> Self {
        let nx = read.len();
        Self {
            read,
            nz,
            sheet: vec![0.0; nx * nz],
            turned: vec![0.0; nx * nz],
            rows: vec![0.0; nx * SIDE],
            hull: Hull::default(),
        }
    }

    fn measure(&mut self, columns: &Columns, y: usize, tall: f32) -> &[f32] {
        let (nx, nz) = (self.read.len(), self.nz);
        for (c, to) in self.sheet.iter_mut().enumerate() {
            *to = upright(columns.runs(c), y, tall);
        }
        for (band, some) in self.sheet.chunks(nx * SIDE).enumerate() {
            let deep = some.len() / nx;
            for (k, row) in some.chunks(nx).enumerate() {
                self.hull.lower(row);
                self.hull.read(|x, v| self.rows[x * SIDE + k] = v);
            }
            for x in (0..nx).filter(|&x| self.read[x]) {
                let to = x * nz + band * SIDE;
                self.turned[to..to + deep].copy_from_slice(&self.rows[x * SIDE..x * SIDE + deep]);
            }
        }
        let read = &self.read;
        for (_, row) in (self.turned.chunks_mut(nz).enumerate()).filter(|r| read[r.0]) {
            self.hull.lower(row);
            self.hull.read(|z, v| row[z] = v);
        }
        &self.turned
    }
}

/// Writes over each cell's clearance its distance, level, to the nearest cell not of its space.
pub(super) fn across(air: &Air, label: &[u32]) {
    super::share((0..air.layers()).collect(), |by| level(air, by, label));
}

fn level(air: &Air, by: usize, label: &[u32]) {
    let [nx, ny, nz] = air.columns.frame.dims;
    let cells = |y: usize| {
        let row = y % SIDE * SIDE * SIDE;
        (air.layer(by)).flat_map(move |b| (0..SIDE * SIDE).map(move |k| b * CELLS + row + k))
    };
    if air.layer(by).is_empty() {
        return;
    }
    let (mut own, mut far) = (vec![NONE; nx * nz], vec![0.0f32; nx * nz]);
    for y in by * SIDE..((by + 1) * SIDE).min(ny) {
        own.fill(NONE);
        for cell in cells(y).filter(|&c| label[c] != NONE) {
            let [x, _, z] = air.place(cell);
            own[x * nz + z] = label[cell];
        }
        ends(&own, &mut far, nz);
        for cell in cells(y).filter(|&c| label[c] != NONE) {
            let [x, _, z] = air.place(cell);
            let steps = ((far[x * nz + z].sqrt() - 0.5) * STEPS).round();
            let steps = steps.min(f32::from(OPEN - 1)) as u16;
            air.clear[cell].store(steps | air.marks(cell) & OPEN, Relaxed);
        }
    }
}

/// The square of how far each cell of a sheet, in rows of `nz`, is from the nearest of another
/// space.
fn ends(own: &[u32], far: &mut [f32], nz: usize) {
    let nx = own.len() / nz;
    for z in 0..nz {
        let mut from = 0;
        for x in 1..=nx {
            if x == nx || own[x * nz + z] != own[from * nz + z] {
                for k in from..x {
                    far[k * nz + z] = ((k + 1 - from).min(x - k) as f32).powi(2);
                }
                from = x;
            }
        }
    }
    let (mut hull, mut line) = (Hull::default(), Vec::new());
    for (own, far) in own.chunks(nz).zip(far.chunks_mut(nz)) {
        let mut from = 0;
        for run in own.chunk_by(|a, b| a == b) {
            let to = &mut far[from..from + run.len()];
            from += run.len();
            if run[0] == NONE {
                continue;
            }
            // It ends at the cells beside the run.
            line.clear();
            line.push(0.0);
            line.extend_from_slice(to);
            line.push(0.0);
            hull.lower(&line);
            hull.read(|k, v| {
                if let Some(to) = k.checked_sub(1).and_then(|k| to.get_mut(k)) {
                    *to = v;
                }
            });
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
