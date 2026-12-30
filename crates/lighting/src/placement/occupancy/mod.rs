mod open_air;
mod voxelize;

use glam::Vec3;

pub(super) use self::open_air::OpenAir;
pub(super) use self::voxelize::spans;
pub use self::voxelize::Solid;
use rusty_scene::Scene;

/// World units.
pub const CELL: f32 = 0.5;
/// About 32 MB of bits; a larger level is gridded coarser.
pub const MAX_CELLS: usize = 256_000_000;
/// World units `Occupancy::clearance` looks at most.
pub const REACH: f32 = 2.0;

#[derive(Clone, Debug)]
pub struct Occupancy {
    pub origin: Vec3,
    pub cell: f32,
    pub dims: [usize; 3],
    solid: Vec<u64>,
}

impl Occupancy {
    pub fn build(solids: &[Solid], cell: f32) -> Option<Self> {
        Self::build_capped(solids, cell, MAX_CELLS)
    }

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

    pub fn from_static_boxes(scene: &Scene, cell: f32) -> Option<Self> {
        let solids: Vec<Solid> = (rusty_scene::lighting::floor::static_boxes(scene).into_iter())
            .map(|(_, (lo, hi))| Solid::cuboid(lo, hi))
            .collect();
        Self::build(&solids, cell)
    }

    pub fn memory_bytes(&self) -> usize {
        self.solid.len() * 8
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

    pub fn is_solid(&self, p: Vec3) -> bool {
        self.cell_of(p)
            .is_some_and(|c| self.solid_cell(c.map(|v| v as i64)))
    }

    pub fn clearance(&self, p: Vec3) -> f32 {
        let q = ((p - self.origin) / self.cell).floor();
        let c = [q.x as i64, q.y as i64, q.z as i64];
        if self.solid_cell(c) {
            return 0.0;
        }
        let reach = (REACH / self.cell).ceil() as i64;
        let mut best = f32::MAX;
        for r in 1..=reach {
            if best <= r as f32 {
                break; // every cell of this shell is farther than the best
            }
            for dz in -r..=r {
                for dy in -r..=r {
                    for dx in -r..=r {
                        if dx.abs().max(dy.abs()).max(dz.abs()) != r {
                            continue;
                        }
                        if self.solid_cell([c[0] + dx, c[1] + dy, c[2] + dz]) {
                            let d = ((dx * dx + dy * dy + dz * dz) as f32).sqrt();
                            best = best.min(d);
                        }
                    }
                }
            }
        }
        ((best - 0.5) * self.cell).clamp(0.0, REACH)
    }

    pub fn ray(&self, from: Vec3, dir: Vec3, max: f32) -> Option<f32> {
        let dir = dir.normalize_or_zero();
        if dir == Vec3::ZERO {
            return None;
        }
        let (enter, leave) = self.span_of(from, dir)?;
        let (mut t, max) = ((enter + 1.0e-4).max(0.0), leave.min(max));
        let mut open = t;
        while t <= max {
            let p = from + dir * t;
            if self.is_solid(p) {
                let (mut a, mut b) = (open, t);
                while b - a > self.cell * 0.01 {
                    let m = (a + b) * 0.5;
                    (a, b) = if self.is_solid(from + dir * m) {
                        (a, m)
                    } else {
                        (m, b)
                    };
                }
                return Some(b);
            }
            open = t;
            t += self.cell * 0.5;
        }
        None
    }

    fn span_of(&self, from: Vec3, dir: Vec3) -> Option<(f32, f32)> {
        let lo = self.origin;
        let hi = lo
            + Vec3::new(
                self.dims[0] as f32,
                self.dims[1] as f32,
                self.dims[2] as f32,
            ) * self.cell;
        let (mut enter, mut leave) = (f32::MIN, f32::MAX);
        for axis in 0..3 {
            let (o, d) = (from[axis], dir[axis]);
            if d.abs() < 1.0e-9 {
                if o < lo[axis] || o >= hi[axis] {
                    return None;
                }
                continue;
            }
            let (a, b) = ((lo[axis] - o) / d, (hi[axis] - o) / d);
            (enter, leave) = (enter.max(a.min(b)), leave.min(a.max(b)));
        }
        (leave >= enter.max(0.0)).then_some((enter, leave - 1.0e-4))
    }

    pub fn solid_fraction(&self, lo: Vec3, hi: Vec3) -> f32 {
        let (mut solid, mut all) = (0usize, 0usize);
        let half = self.cell * 0.5;
        let mut z = lo.z + half;
        while z < hi.z {
            let mut y = lo.y + half;
            while y < hi.y {
                let mut x = lo.x + half;
                while x < hi.x {
                    all += 1;
                    solid += usize::from(self.is_solid(Vec3::new(x, y, z)));
                    x += self.cell;
                }
                y += self.cell;
            }
            z += self.cell;
        }
        if all == 0 {
            return 0.0;
        }
        solid as f32 / all as f32
    }
}

fn product(dims: [usize; 3]) -> usize {
    dims.iter().fold(1usize, |n, &d| n.saturating_mul(d))
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
