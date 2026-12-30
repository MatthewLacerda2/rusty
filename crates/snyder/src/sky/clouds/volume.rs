use glam::{IVec3, Vec2, Vec3};

use crate::bands::for_each_row;
use crate::hash::unit2;
use crate::image_buf::Rgba;
use crate::ops::generators::noise::signed_fbm;

/// Round lumps with creases between them, in a cube that tiles, from -1 to 1.
pub struct Billows(Box<[f32; SIDE * SIDE * SIDE]>);

/// Soft hills in a square that tiles, from -1 to 1.
pub struct Hills(Box<[f32; WIDE * WIDE]>);

/// Powers of two, which `read` masks by.
const SIDE: usize = 64;
const WIDE: usize = 256;
/// Cells of the coarsest octave to a tile, of both.
pub const CELLS: f32 = 4.0;
const OCTAVES: [(i32, f32); 3] = [(4, 0.6), (8, 0.27), (16, 0.13)];

impl Billows {
    pub fn new() -> Self {
        let scattered = OCTAVES.map(|(cells, _)| Scattered::new(cells));
        let mut texels = vec![[0.0; 4]; SIDE * SIDE * SIDE / 4];
        for_each_row(&mut texels, SIDE / 4, |row, out| {
            for (x, value) in out.iter_mut().flatten().enumerate() {
                let at = Vec3::new(x as f32, (row % SIDE) as f32, (row / SIDE) as f32);
                let octaves = OCTAVES.iter().enumerate();
                let sum = octaves.map(|(i, &(cells, weight))| {
                    // Moved, so no octave has its lattice on another's.
                    let at = at / SIDE as f32 + 0.37 * i as f32;
                    -scattered[i].nearest(at * cells as f32) * weight
                });
                *value = sum.sum();
            }
        });
        Self(spread(texels))
    }

    /// `at` in tiles.
    #[inline(always)]
    pub fn read(&self, at: Vec3) -> f32 {
        let at = at * SIDE as f32;
        let low = at.floor();
        let f = at - low;
        // Wrapped before the cast: a texel can be under 0.
        let [x, y, z] = (low.as_ivec3() & (SIDE as i32 - 1))
            .as_usizevec3()
            .to_array();
        let node =
            |x: usize, y: usize, z: usize| self.0[(z % SIDE * SIDE + y % SIDE) * SIDE + x % SIDE];
        let along = |y, z| lerp(node(x, y, z), node(x + 1, y, z), f.x);
        let across = |z| lerp(along(y, z), along(y + 1, z), f.y);
        lerp(across(z), across(z + 1), f.z)
    }
}

impl Hills {
    pub fn new() -> Self {
        let mut texels = vec![[0.0; 4]; WIDE * WIDE / 4];
        for_each_row(&mut texels, WIDE / 4, |row, out| {
            for (x, value) in out.iter_mut().flatten().enumerate() {
                let [u, v] = [x, row].map(|c| c as f32 / WIDE as f32);
                *value = signed_fbm(u, v, CELLS, 3, 0x6869);
            }
        });
        Self(spread(texels))
    }

    /// `at` in tiles.
    #[inline(always)]
    pub fn read(&self, at: Vec2) -> f32 {
        let at = at * WIDE as f32;
        let low = at.floor();
        let f = at - low;
        let [x, y] = (low.as_ivec2() & (WIDE as i32 - 1))
            .as_usizevec2()
            .to_array();
        let node = |x: usize, y: usize| self.0[y % WIDE * WIDE + x % WIDE];
        let along = |y| lerp(node(x, y), node(x + 1, y), f.x);
        lerp(along(y), along(y + 1), f.y)
    }
}

#[inline(always)]
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// To fill -1 to 1.
fn spread<const N: usize>(texels: Vec<Rgba>) -> Box<[f32; N]> {
    let mut values: Box<[f32; N]> = Box::new([0.0; N]);
    values.copy_from_slice(texels.as_flattened());
    let ends = |(low, high): (f32, f32), v: &f32| (low.min(*v), high.max(*v));
    let (low, high) = values.iter().fold((f32::MAX, f32::MIN), ends);
    for value in values.iter_mut() {
        *value = 2.0 * (*value - low) / (high - low) - 1.0;
    }
    values
}

/// Points scattered one to a cell of a tile.
struct Scattered {
    cells: i32,
    points: Vec<Vec3>,
}

impl Scattered {
    fn new(cells: i32) -> Self {
        let points = (0..cells.pow(3)).map(|i| {
            let [x, y, z] = [i % cells, i / cells % cells, i / (cells * cells)].map(i64::from);
            let place = [0, 1, 2].map(|axis| unit2(x + 64 * axis, y, z as u64, cells as u64));
            Vec3::from_array(place)
        });
        Self {
            cells,
            points: points.collect(),
        }
    }

    /// The distance to the nearest.
    fn nearest(&self, at: Vec3) -> f32 {
        let base = at.floor().as_ivec3();
        let mut least = f32::MAX;
        for i in 0..27 {
            let cell = base + IVec3::new(i % 3, i / 3 % 3, i / 9) - 1;
            let [x, y, z] = cell.rem_euclid(IVec3::splat(self.cells)).to_array();
            let point = self.points[((z * self.cells + y) * self.cells + x) as usize];
            least = least.min((cell.as_vec3() + point).distance_squared(at));
        }
        least.sqrt()
    }
}

#[cfg(test)]
#[path = "volume_tests.rs"]
mod tests;
