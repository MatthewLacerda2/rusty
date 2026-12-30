use glam::Vec3;

use super::Occupancy;

/// Half cells a surface's air may start from it: its own cell reads solid.
const STEPS: usize = 4;

/// The free cells joined, face to face, to the ones it was filled from.
pub struct OpenAir {
    grid: Occupancy,
    filled: Vec<u64>,
}

impl OpenAir {
    /// Filled from the air over each surface point, along its direction.
    pub fn fill(grid: Occupancy, from: impl IntoIterator<Item = (Vec3, Vec3)>) -> Self {
        let mut air = Self {
            filled: vec![0; grid.solid.len()],
            grid,
        };
        let mut open = Vec::new();
        for (at, out) in from {
            let Some(cell) = air.air_over(at, out) else {
                continue;
            };
            air.enter(cell, &mut open);
            while let Some([x, y, z]) = open.pop() {
                let [nx, ny, nz] = air.grid.dims;
                let around = [
                    (x > 0).then(|| [x - 1, y, z]),
                    (x + 1 < nx).then(|| [x + 1, y, z]),
                    (y > 0).then(|| [x, y - 1, z]),
                    (y + 1 < ny).then(|| [x, y + 1, z]),
                    (z > 0).then(|| [x, y, z - 1]),
                    (z + 1 < nz).then(|| [x, y, z + 1]),
                ];
                for next in around.into_iter().flatten() {
                    air.enter(next, &mut open);
                }
            }
        }
        air
    }

    /// Whether the air in front of a surface point is filled.
    pub fn is_over(&self, at: Vec3, out: Vec3) -> bool {
        self.air_over(at, out).is_some_and(|c| {
            let i = self.index(c);
            self.filled[i / 64] >> (i % 64) & 1 == 1
        })
    }

    fn air_over(&self, at: Vec3, out: Vec3) -> Option<[usize; 3]> {
        (0..=STEPS)
            .filter_map(|k| (self.grid).cell_of(at + out * (k as f32 * 0.5 * self.grid.cell)))
            .find(|c| !self.grid.solid_cell(c.map(|v| v as i64)))
    }

    fn enter(&mut self, cell: [usize; 3], open: &mut Vec<[usize; 3]>) {
        let i = self.index(cell);
        let bit = 1 << (i % 64);
        if (self.filled[i / 64] | self.grid.solid[i / 64]) & bit == 0 {
            self.filled[i / 64] |= bit;
            open.push(cell);
        }
    }

    fn index(&self, [x, y, z]: [usize; 3]) -> usize {
        let [nx, ny, _] = self.grid.dims;
        (z * ny + y) * nx + x
    }
}
