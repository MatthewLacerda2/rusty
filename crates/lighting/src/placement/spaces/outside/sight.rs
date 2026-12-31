use glam::Vec3;

use super::super::air::STEPS;
use super::super::cut::NONE;
use super::super::Spaces;

/// The grid as another reads it: a cell is its number, under [`Spaces::cell_count`].
impl Spaces {
    /// Its least corner, and its cells along each axis.
    pub fn grid(&self) -> (Vec3, [usize; 3]) {
        (self.air.columns.frame.origin, self.air.columns.frame.dims)
    }

    pub fn cell_count(&self) -> usize {
        self.label.len()
    }

    pub fn cell_at(&self, p: Vec3) -> Option<usize> {
        let frame = &self.air.columns.frame;
        let at = ((p - frame.origin) / frame.cell).floor().as_ivec3();
        self.air.cell(at.to_array())
    }

    pub fn centre(&self, cell: usize) -> Vec3 {
        self.air.centre(cell)
    }

    /// Its place in `spaces`.
    pub fn space_of(&self, cell: usize) -> Option<usize> {
        let label = self.label[cell];
        (label != NONE).then_some(label as usize)
    }

    pub fn beside(&self, cell: usize) -> [Option<usize>; 6] {
        self.air.beside(cell)
    }

    /// Metres, level, to the nearest place not of its space.
    pub fn room(&self, cell: usize) -> f32 {
        f32::from(self.air.across(cell)) / STEPS * self.cell()
    }

    /// Of an opening: each a cell of its lower space and the one across.
    pub fn faces(&self, opening: usize) -> impl Iterator<Item = [usize; 2]> + '_ {
        let to = self.openings[opening].spaces[1];
        let across = move |&cell: &usize| {
            let there = self.beside(cell).into_iter().flatten();
            there
                .filter(move |&n| self.space_of(n) == Some(to))
                .map(move |n| [cell, n])
        };
        self.faces[opening].iter().flat_map(across)
    }

    pub fn place(&self, cell: usize) -> [i32; 3] {
        self.air.place(cell).map(|v| v as i32)
    }

    /// The ends of a box all of its space.
    pub fn clear_box(&self, cell: usize) -> [[i32; 3]; 2] {
        let own = self.label[cell];
        let free = |at: [i32; 3]| self.air.cell(at).is_some_and(|c| self.label[c] == own);
        let mut ends = [self.place(cell); 2];
        let mut growing: Vec<(usize, usize)> = (0..6).map(|k| (k / 3, k % 3)).collect();
        while !growing.is_empty() {
            growing.retain(|&(end, axis)| {
                let mut side = ends;
                side[end][axis] += [-1, 1][end];
                side[1 - end][axis] = side[end][axis];
                let [lo, hi] = side;
                let clear = (lo[1]..=hi[1])
                    .all(|y| (lo[2]..=hi[2]).all(|z| (lo[0]..=hi[0]).all(|x| free([x, y, z]))));
                if clear {
                    ends[end][axis] = lo[axis];
                }
                clear
            });
        }
        ends
    }

    /// Whether the straight line between two cells' middles stays in their one space, and so do
    /// all the cells about an edge or a corner it passes.
    pub fn sees(&self, a: usize, b: usize) -> bool {
        let own = self.label[a];
        if own == NONE || self.label[b] != own {
            return false;
        }
        let place = |c: usize| self.air.place(c).map(|v| v as i32);
        let (mut at, to) = (place(a), place(b));
        let way = [0, 1, 2].map(|k| (to[k] - at[k]).signum());
        let far = [0, 1, 2].map(|k| i64::from((to[k] - at[k]).abs()));
        // Its crossings along an axis are at odd parts of twice the way.
        let mut next = [1i64; 3];
        let free = |at: [i32; 3]| self.air.cell(at).is_some_and(|c| self.label[c] == own);
        while at != to {
            let before = |j: usize, k: usize| next[j] * far[k] < next[k] * far[j];
            let going = |k: &usize| next[*k] < 2 * far[*k];
            let first = (0..3).filter(going).reduce(|j, k| match before(k, j) {
                true => k,
                false => j,
            });
            let Some(first) = first else { return true };
            let now = [0, 1, 2].map(|k| going(&k) && next[k] * far[first] == next[first] * far[k]);
            let steps = (1..8u8).filter(|s| (0..3).all(|k| s >> k & 1 == 0 || now[k]));
            for step in steps {
                let by = [0, 1, 2].map(|k| if step >> k & 1 == 1 { way[k] } else { 0 });
                if !free([0, 1, 2].map(|k| at[k] + by[k])) {
                    return false;
                }
            }
            for k in (0..3).filter(|&k| now[k]) {
                at[k] += way[k];
                next[k] += 2;
            }
        }
        true
    }
}
