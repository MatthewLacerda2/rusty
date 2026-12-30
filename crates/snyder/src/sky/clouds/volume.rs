use glam::{IVec3, Vec2, Vec3};

use crate::bands::for_each_row;
use crate::hash::unit2;
use crate::image_buf::Rgba;
use crate::ops::generators::noise::signed_fbm;

/// Round lumps with creases between them, in a cube that tiles, from -1 to 1.
pub struct Billows(Box<[f32; SIDE * SIDE * SIDE]>);

/// Soft hills in a square that tiles, from -1 to 1.
pub struct Hills(Box<[f32; WIDE * WIDE]>);

const SIDE: usize = 64;
const WIDE: usize = 256;
/// Cells of the coarsest octave to a tile, of both.
pub const CELLS: f32 = 4.0;
const OCTAVES: [(i32, f32); 3] = [(4, 0.6), (8, 0.27), (16, 0.13)];

impl Billows {
    pub fn new() -> Self {
        let mut texels = vec![[0.0; 4]; SIDE * SIDE * SIDE / 4];
        for_each_row(&mut texels, SIDE / 4, |row, out| {
            for (x, value) in out.iter_mut().flatten().enumerate() {
                let at = Vec3::new(x as f32, (row % SIDE) as f32, (row / SIDE) as f32);
                let octaves = OCTAVES.iter().enumerate();
                let sum = octaves.map(|(i, &(cells, weight))| {
                    // Moved, so no octave has its lattice on another's.
                    let at = at / SIDE as f32 + 0.37 * i as f32;
                    -nearest(at * cells as f32, cells) * weight
                });
                *value = sum.sum();
            }
        });
        Self(spread(texels))
    }

    /// `at` in tiles.
    #[inline]
    pub fn read(&self, at: Vec3) -> f32 {
        let at = at * SIDE as f32;
        let low = at.floor();
        let f = at - low;
        let [x, y, z] = low.as_ivec3().to_array().map(|c| c as usize);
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
    #[inline]
    pub fn read(&self, at: Vec2) -> f32 {
        let at = at * WIDE as f32;
        let low = at.floor();
        let f = at - low;
        let [x, y] = low.as_ivec2().to_array().map(|c| c as usize);
        let node = |x: usize, y: usize| self.0[y % WIDE * WIDE + x % WIDE];
        let along = |y| lerp(node(x, y), node(x + 1, y), f.x);
        lerp(along(y), along(y + 1), f.y)
    }
}

#[inline]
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

fn hashed(cell: IVec3, cells: i32, salt: i64) -> f32 {
    let [x, y, z] = cell
        .rem_euclid(IVec3::splat(cells))
        .to_array()
        .map(i64::from);
    unit2(x + 64 * salt, y, z as u64, cells as u64)
}

/// The distance to the nearest of the points scattered one to a cell.
fn nearest(at: Vec3, cells: i32) -> f32 {
    let base = at.floor().as_ivec3();
    let mut least = f32::MAX;
    for i in 0..27 {
        let cell = base + IVec3::new(i % 3, i / 3 % 3, i / 9) - 1;
        let point = Vec3::from_array([0, 1, 2].map(|salt| hashed(cell, cells, salt)));
        least = least.min((cell.as_vec3() + point).distance_squared(at));
    }
    least.sqrt()
}
