//! A tile of n² cells sits only at a Z-order index that is a multiple of n², an aligned square;
//! the first free run wins, so placement is deterministic.

use super::fit::AtlasSize;
use super::plan::MIN_TILE;

#[derive(Clone, Debug, Default)]
pub(super) struct CellGrid {
    used: Vec<bool>,
}

impl CellGrid {
    pub(super) fn new(size: AtlasSize) -> Self {
        Self {
            used: vec![false; size.cells() as usize],
        }
    }

    pub(super) fn emptied(&self) -> Self {
        Self {
            used: vec![false; self.used.len()],
        }
    }

    /// What is past a smaller atlas must be free.
    pub(super) fn resize(&mut self, size: AtlasSize) {
        let cells = size.cells() as usize;
        debug_assert!(
            !self.used.iter().skip(cells).any(|&used| used),
            "a tile is cut off"
        );
        self.used.resize(cells, false);
    }

    pub(super) fn cells(&self) -> u32 {
        self.used.len() as u32
    }

    pub(super) fn place(&mut self, size: u32) -> Option<[u32; 2]> {
        let run = cells(size);
        let start = (0..self.cells())
            .step_by(run as usize)
            .find(|&i| (i..i + run).all(|c| !self.used[c as usize]))?;
        self.mark(start, run, true);
        Some(cell_origin(start))
    }

    /// `count` tiles, all or none, from the end [`Self::place`] fills last.
    pub(super) fn place_last(&mut self, size: u32, count: u32) -> Option<Vec<[u32; 2]>> {
        let run = cells(size);
        let free = |i: &u32| (*i..*i + run).all(|c| !self.used[c as usize]);
        let starts: Vec<u32> = (0..self.cells())
            .step_by(run as usize)
            .rev()
            .filter(free)
            .take(count as usize)
            .collect();
        if starts.len() < count as usize {
            return None;
        }
        starts.iter().for_each(|&i| self.mark(i, run, true));
        Some(starts.into_iter().map(cell_origin).collect())
    }

    /// False past the atlas.
    pub(super) fn is_free(&self, origin: [u32; 2], size: u32) -> bool {
        let mut run = cell_index(origin)..end(origin, size);
        run.all(|c| self.used.get(c as usize) == Some(&false))
    }

    pub(super) fn take(&mut self, origin: [u32; 2], size: u32) {
        self.mark(cell_index(origin), cells(size), true);
    }

    pub(super) fn free(&mut self, origin: [u32; 2], size: u32) {
        let run = cells(size);
        let start = cell_index(origin);
        debug_assert!(
            (start..start + run).all(|c| self.used[c as usize]),
            "freeing a tile the grid does not hold"
        );
        self.mark(start, run, false);
    }

    pub(super) fn free_cells(&self) -> u32 {
        self.used.iter().filter(|u| !**u).count() as u32
    }

    fn mark(&mut self, start: u32, run: u32, used: bool) {
        for c in start..start + run {
            self.used[c as usize] = used;
        }
    }
}

pub(super) fn cells(size: u32) -> u32 {
    (size / MIN_TILE).pow(2)
}

/// The cell after a tile's last.
pub(super) fn end(origin: [u32; 2], size: u32) -> u32 {
    cell_index(origin) + cells(size)
}

/// Its even bits are x, its odd bits y.
fn cell_origin(index: u32) -> [u32; 2] {
    let compact = |mut v: u32| {
        let mut out = 0;
        for bit in 0..16 {
            out |= (v & 1) << bit;
            v >>= 2;
        }
        out
    };
    [compact(index) * MIN_TILE, compact(index >> 1) * MIN_TILE]
}

fn cell_index(origin: [u32; 2]) -> u32 {
    let spread = |v: u32| (0..16).fold(0, |out, bit| out | (((v >> bit) & 1) << (2 * bit)));
    let [x, y] = origin.map(|v| v / MIN_TILE);
    spread(x) | (spread(y) << 1)
}
