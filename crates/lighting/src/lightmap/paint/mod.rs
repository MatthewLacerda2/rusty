//! What a surface shader draws, as a bake's rays read it: a grid of samples over each triangle,
//! as a mesh may have no UV of its own.

mod ask;
mod layers;
mod sheet;

use std::fmt;

use glam::Vec3;

pub(super) use layers::Coat;
pub use sheet::{Corner, Sheet};

/// Its triangles' samples, row by row toward the third corner, each row one shorter.
#[derive(Clone, PartialEq)]
pub struct Paint {
    /// Per triangle, its first sample and its samples along an edge.
    pub tris: Vec<[u32; 2]>,
    /// Albedo as RGBA8, linear; emission as RGB9E5.
    pub samples: Vec<[u32; 2]>,
}

/// Its samples hashed: a bake's report prints every run.
impl fmt::Debug for Paint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut hash = rusty_core::hash::Content::default();
        let words = self.tris.iter().chain(&self.samples).flatten();
        words.for_each(|w| hash.write(&w.to_le_bytes()));
        write!(f, "{:016x}", hash.finish())
    }
}

pub fn sample_count(side: u32) -> u32 {
    side * (side + 1) / 2
}

fn place(side: u32, i: u32, j: u32) -> u32 {
    j * side - j * j.saturating_sub(1) / 2 + i
}

fn cell(side: u32, u: f32, v: f32) -> u32 {
    let j = ((v * side as f32) as u32).min(side - 1);
    let i = ((u * side as f32) as u32).min(side - 1 - j);
    place(side, i, j)
}

/// A sample's albedo and emission.
pub type Drawn = [Vec3; 2];

impl Paint {
    pub fn of(sides: &[u32], drawn: &[Drawn]) -> Self {
        let mut first = 0;
        let tri = |&side: &u32| {
            let at = first;
            first += sample_count(side);
            [at, side]
        };
        let tris = sides.iter().map(tri).collect();
        let samples = drawn.iter().map(|&[a, e]| [rgba8(a), rgb9e5(e)]).collect();
        Self { tris, samples }
    }

    fn at(&self, nth: u32, u: f32, v: f32) -> [u32; 2] {
        let [first, side] = self.tris[nth as usize];
        self.samples[(first + cell(side, u, v)) as usize]
    }

    /// `u` along the triangle's first edge, `v` along its second.
    pub(super) fn albedo(&self, nth: u32, u: f32, v: f32) -> Vec3 {
        from_rgba8(self.at(nth, u, v)[0])
    }

    pub(super) fn emission(&self, nth: u32, u: f32, v: f32) -> Vec3 {
        from_rgb9e5(self.at(nth, u, v)[1])
    }

    pub(super) fn average(&self, areas: impl Iterator<Item = f32>) -> Drawn {
        let (mut sum, mut whole) = ([Vec3::ZERO; 2], 0.0);
        for (&[first, side], area) in self.tris.iter().zip(areas) {
            if !area.is_finite() {
                continue;
            }
            // One on the third edge covers half of another's area.
            let part = area / (side * side) as f32;
            whole += area;
            for j in 0..side {
                for i in 0..side - j {
                    let [a, e] = self.samples[(first + place(side, i, j)) as usize];
                    let w = if i + j + 1 == side { part } else { 2.0 * part };
                    sum[0] += from_rgba8(a) * w;
                    sum[1] += from_rgb9e5(e) * w;
                }
            }
        }
        match whole > 0.0 {
            true => sum.map(|s| s / whole),
            false => sum,
        }
    }
}

fn rgba8(c: Vec3) -> u32 {
    let byte = |c: f32| (c.clamp(0.0, 1.0) * 255.0).round() as u8;
    u32::from_le_bytes([byte(c.x), byte(c.y), byte(c.z), u8::MAX])
}

fn from_rgba8(word: u32) -> Vec3 {
    let [r, g, b, _] = word.to_le_bytes().map(|b| f32::from(b) / 255.0);
    Vec3::new(r, g, b)
}

/// RGB9E5's largest.
const MOST: f32 = 65408.0;

fn rgb9e5(c: Vec3) -> u32 {
    let keep = |c: f32| if c > 0.0 { c.min(MOST) } else { 0.0 };
    let c = [keep(c.x), keep(c.y), keep(c.z)];
    let peak = c[0].max(c[1]).max(c[2]);
    if peak <= 0.0 {
        return 0;
    }
    let step = |e: i32| 2f32.powi(e - 24);
    let exponent = (peak.to_bits() >> 23) as i32 - 127;
    let mut e = (exponent + 16).clamp(0, 31);
    if (peak / step(e)).round() > 511.0 && e < 31 {
        e += 1;
    }
    let [r, g, b] = c.map(|c| ((c / step(e)).round() as u32).min(511));
    r | g << 9 | b << 18 | (e as u32) << 27
}

fn from_rgb9e5(word: u32) -> Vec3 {
    let part = |shift: u32| ((word >> shift) & 511) as f32;
    Vec3::new(part(0), part(9), part(18)) * 2f32.powi((word >> 27) as i32 - 24)
}

#[cfg(test)]
mod tests;
