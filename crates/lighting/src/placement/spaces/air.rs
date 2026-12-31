use std::sync::atomic::{AtomicU16, Ordering::Relaxed};

use glam::Vec3;

use super::columns::Columns;
use super::lid;

pub(super) const SIDE: usize = 8;
pub(super) const CELLS: usize = SIDE * SIDE * SIDE;
const NONE: u32 = u32::MAX;

/// Steps of a clearance in a cell.
pub(super) const STEPS: f32 = 8.0;
pub(super) const MOST: u16 = 0x1fff;
pub(super) const OPEN: u16 = 0x8000;

/// The air worth a space; a block with none is not stored.
pub(super) struct Air {
    pub columns: Columns,
    /// Per column, the cell under which the air is enclosed.
    lid: Vec<u32>,
    grid: [usize; 3],
    table: Vec<u32>,
    pub blocks: Vec<u32>,
    corners: Vec<[u32; 3]>,
    /// Per cell, its clearance and marks; 0 with no air worth a space.
    pub clear: Vec<AtomicU16>,
}

impl Clone for Air {
    fn clone(&self) -> Self {
        let marks = self.clear.iter().map(|c| c.load(Relaxed));
        Self {
            columns: self.columns.clone(),
            lid: self.lid.clone(),
            grid: self.grid,
            table: self.table.clone(),
            blocks: self.blocks.clone(),
            corners: self.corners.clone(),
            clear: marks.map(AtomicU16::new).collect(),
        }
    }
}

impl Air {
    pub fn of(columns: Columns) -> Self {
        let dims = columns.frame.dims;
        let grid = dims.map(|n| n.div_ceil(SIDE));
        let (lid, skin) = lid::over(&columns);
        let mut table = vec![NONE; grid.iter().product()];
        for z in 0..dims[2] {
            for x in 0..dims[0] {
                let c = z * dims[0] + x;
                let Some(&(floor, _)) = columns.runs(c).first() else {
                    continue;
                };
                let top = (lid[c].max(skin[c]) as usize).min(dims[1]);
                for by in floor as usize / SIDE..top.div_ceil(SIDE) {
                    table[(by * grid[2] + z / SIDE) * grid[0] + x / SIDE] = 0;
                }
            }
        }
        let mut blocks = Vec::new();
        for (key, slot) in table.iter_mut().enumerate().filter(|(_, s)| **s == 0) {
            *slot = blocks.len() as u32;
            blocks.push(key as u32);
        }
        let corners = (blocks.iter())
            .map(|&key| {
                let (x, rest) = (key as usize % grid[0], key as usize / grid[0]);
                [x, rest / grid[2], rest % grid[2]].map(|v| (v * SIDE) as u32)
            })
            .collect();
        Self {
            columns,
            lid,
            grid,
            table,
            blocks,
            corners,
            clear: Vec::new(),
        }
    }

    pub fn cells(&self) -> usize {
        self.blocks.len() * CELLS
    }

    /// With room for its cells.
    pub fn stored(mut self) -> Self {
        let cells = self.cells();
        self.clear.resize_with(cells, AtomicU16::default);
        self
    }

    pub fn centre(&self, cell: usize) -> Vec3 {
        let at = self.place(cell).map(|v| v as f32 + 0.5);
        self.columns.frame.origin + Vec3::from(at) * self.columns.frame.cell
    }

    pub fn encloses(&self, column: usize, y: usize) -> bool {
        (y as u32) < self.lid[column]
    }

    /// The stored blocks of a layer.
    pub fn layer(&self, by: usize) -> std::ops::Range<usize> {
        let per = self.grid[0] * self.grid[2];
        let at = |by: usize| self.blocks.partition_point(|&k| (k as usize) < by * per);
        at(by)..at(by + 1)
    }

    pub fn layers(&self) -> usize {
        self.grid[1]
    }

    pub fn corner(&self, block: usize) -> [usize; 3] {
        self.corners[block].map(|v| v as usize)
    }

    pub fn place(&self, cell: usize) -> [usize; 3] {
        let ([x, y, z], i) = (self.corner(cell / CELLS), cell % CELLS);
        [x + i % SIDE, y + i / SIDE / SIDE, z + i / SIDE % SIDE]
    }

    /// Of an [`Air::inner`] cell.
    pub fn within(cell: usize, [x, y, z]: [i32; 3]) -> usize {
        cell.wrapping_add_signed((x + (z + y * SIDE as i32) * SIDE as i32) as isize)
    }

    /// All 26 neighbours in its block.
    pub fn inner(cell: usize) -> bool {
        let i = cell % CELLS;
        [i % SIDE, i / SIDE % SIDE, i / SIDE / SIDE]
            .iter()
            .all(|&v| v > 0 && v + 1 < SIDE)
    }

    /// The stored cell at a place, off the grid none.
    pub fn cell(&self, at: [i32; 3]) -> Option<usize> {
        let dims = self.columns.frame.dims;
        if (0..3).any(|a| at[a] < 0 || at[a] as usize >= dims[a]) {
            return None;
        }
        let [x, y, z] = at.map(|v| v as usize);
        let key = (y / SIDE * self.grid[2] + z / SIDE) * self.grid[0] + x / SIDE;
        let block = self.table[key];
        (block != NONE)
            .then(|| block as usize * CELLS + (y % SIDE * SIDE + z % SIDE) * SIDE + x % SIDE)
    }

    pub fn beside(&self, cell: usize) -> [Option<usize>; 6] {
        let i = cell % CELLS;
        let [x, y, z] = [i % SIDE, i / SIDE / SIDE, i / SIDE % SIDE];
        let far = |axis: usize, up: bool| {
            let mut at = self.place(cell).map(|v| v as i32);
            at[axis] += if up { 1 } else { -1 };
            self.cell(at)
        };
        let side = |v: usize, by: usize, axis: usize| {
            [
                if v > 0 {
                    Some(cell - by)
                } else {
                    far(axis, false)
                },
                if v + 1 < SIDE {
                    Some(cell + by)
                } else {
                    far(axis, true)
                },
            ]
        };
        let ([a, b], [c, d], [e, f]) = (side(x, 1, 0), side(z, SIDE, 2), side(y, SIDE * SIDE, 1));
        [a, b, c, d, e, f]
    }

    pub fn marks(&self, cell: usize) -> u16 {
        self.clear[cell].load(Relaxed)
    }

    /// In steps; 0 where there is no air.
    pub fn clearance(&self, cell: usize) -> u16 {
        self.marks(cell) & MOST
    }

    /// In steps, level to where its space ends, once `clearance::across` has run.
    pub fn across(&self, cell: usize) -> u16 {
        self.marks(cell) & !OPEN
    }

    pub fn is_open(&self, cell: usize) -> bool {
        self.marks(cell) & OPEN != 0
    }
}
