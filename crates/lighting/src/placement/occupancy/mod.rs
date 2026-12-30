mod open_air;
mod voxelize;

use glam::Vec3;

pub(super) use self::open_air::OpenAir;
pub(super) use self::voxelize::spans;
pub use self::voxelize::Solid;

/// World units.
pub const CELL: f32 = 0.5;

#[derive(Clone, Debug)]
pub struct Occupancy {
    pub origin: Vec3,
    pub cell: f32,
    pub dims: [usize; 3],
    solid: Vec<u64>,
}

impl Occupancy {
    /// A larger level is gridded coarser.
    pub(super) fn build_capped(solids: &[Solid], cell: f32, max_cells: usize) -> Option<Self> {
        let mut grid = Self::frame(solids, cell, |dims| product(dims) <= max_cells)?;
        grid.solid = voxelize::mark(&grid, solids);
        Some(grid)
    }

    /// The grid over the solids with no cell marked, its cell grown until it fits.
    pub(super) fn frame(
        solids: &[Solid],
        cell: f32,
        fits: impl Fn([usize; 3]) -> bool,
    ) -> Option<Self> {
        let (lo, hi) = (solids.iter().filter_map(Solid::bounds))
            .reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))?;
        if !(hi - lo).is_finite() {
            return None; // corners so far apart their span overflows
        }
        let mut cell = cell.max(0.05);
        let dims = |cell: f32| {
            ((hi - lo) / cell)
                .ceil()
                .as_uvec3()
                .to_array()
                .map(|n| n as usize + 2)
        };
        while !fits(dims(cell)) {
            cell *= 1.25;
        }
        Some(Self {
            origin: lo - Vec3::splat(cell),
            cell,
            dims: dims(cell),
            solid: Vec::new(),
        })
    }

    fn cell_of(&self, p: Vec3) -> Option<[usize; 3]> {
        let c = ((p - self.origin) / self.cell).floor();
        let [nx, ny, nz] = self.dims;
        let inside = c.cmpge(Vec3::ZERO).all()
            && (c.x as usize) < nx
            && (c.y as usize) < ny
            && (c.z as usize) < nz;
        inside.then_some([c.x as usize, c.y as usize, c.z as usize])
    }

    fn solid_cell(&self, [x, y, z]: [i64; 3]) -> bool {
        let [nx, ny, nz] = self.dims.map(|n| n as i64);
        if x < 0 || y < 0 || z < 0 || x >= nx || y >= ny || z >= nz {
            return false;
        }
        let i = ((z * ny + y) * nx + x) as usize;
        self.solid[i / 64] >> (i % 64) & 1 == 1
    }
}

fn product(dims: [usize; 3]) -> usize {
    dims.iter().fold(1usize, |n, &d| n.saturating_mul(d))
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
