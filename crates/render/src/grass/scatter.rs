//! A pure function of the seed, the ground and the settings, never the entity.

use glam::Vec3;

use super::mask::Mask;
use super::surface::{inside, CellAt, Corner, Surface};
use rusty_components::GrassRendererComponent;

/// Read by `clump_placement` in `forward/bindings.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct Clump {
    /// From the entity's position.
    pub at: [f32; 3],
    /// Low half: its turn about the vertical. High: its size over [`SIZE_CAP`].
    pub turn_size: u32,
}

/// The largest setting, varied to its full: `CLUMP_SIZE_CAP` in `forward/bindings.wgsl`.
pub(super) const SIZE_CAP: f32 = 16.0;

/// A cell.
const MOST: usize = 1 << 16;

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Sowing {
    pub seed: u32,
    pub density: f32,
    pub size: f32,
    pub size_variation: f32,
}

/// SplitMix64.
struct Dice(u64);

impl Dice {
    fn new(seed: u32, (x, z): CellAt, tri: u32) -> Self {
        let mut dice = Self(u64::from(seed));
        for word in [x as u32, z as u32, tri] {
            dice.0 = dice.step() ^ u64::from(word);
        }
        dice
    }

    fn step(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn roll(&mut self) -> f32 {
        (self.step() >> 40) as f32 / (1u32 << 24) as f32
    }
}

/// The R2 sequence's: even, where plain chance leaves gaps.
const SPREAD: [f64; 2] = [0.754_877_666_246_693, 0.569_840_290_998_053];

fn spread(from: f32, k: usize, axis: usize) -> f32 {
    ((f64::from(from) + (k + 1) as f64 * SPREAD[axis]).fract() as f32).min(0.999_999)
}

pub(super) fn sow((surface, cell): (&Surface, CellAt), sowing: &Sowing, mask: &Mask) -> Vec<Clump> {
    let mut clumps = Vec::new();
    for (tri, corners) in surface.triangles(cell) {
        let patch = Patch::new(inside(corners, cell));
        let mut dice = Dice::new(sowing.seed, cell, tri);
        // A part of a clump grows by chance, so small triangles add up.
        let count = (patch.area * sowing.density + dice.roll()) as usize;
        let from = [dice.roll(), dice.roll()];
        for k in 0..count {
            if clumps.len() >= MOST {
                return clumps;
            }
            let at = patch.point(spread(from[0], k, 0), spread(from[1], k, 1));
            let (turn, size, chance) = (dice.roll(), dice.roll(), dice.roll());
            if chance < mask.at(&at) {
                clumps.push(sowing.clump(at.at, turn, size));
            }
        }
    }
    clumps
}

impl Sowing {
    pub(super) fn of(grass: &GrassRendererComponent) -> Self {
        Self {
            seed: grass.seed,
            density: grass.density,
            size: grass.size,
            size_variation: grass.size_variation,
        }
    }

    fn clump(&self, at: Vec3, turn: f32, size: f32) -> Clump {
        let size = self.size * (1.0 + self.size_variation * (size * 2.0 - 1.0));
        let half = |v: f32| (v.clamp(0.0, 1.0) * 65535.0).round() as u32;
        Clump {
            at: at.to_array(),
            turn_size: half(turn) | half(size / SIZE_CAP) << 16,
        }
    }

    pub(super) fn largest(&self) -> f32 {
        self.size * (1.0 + self.size_variation)
    }
}

struct Patch {
    ring: Vec<Corner>,
    upto: Vec<f32>,
    area: f32,
}

impl Patch {
    fn new(ring: Vec<Corner>) -> Self {
        let mut area = 0.0;
        let fan = (1..ring.len().saturating_sub(1)).map(|i| {
            let [a, b, c] = [ring[0], ring[i], ring[i + 1]].map(|c| c.at);
            area += (b - a).cross(c - a).length() * 0.5;
            area
        });
        let upto = fan.collect();
        Self { ring, upto, area }
    }

    fn point(&self, u: f32, v: f32) -> Corner {
        let target = u * self.area;
        let last = self.upto.len() - 1;
        let i = self.upto.partition_point(|&end| end <= target).min(last);
        let start = i.checked_sub(1).map_or(0.0, |p| self.upto[p]);
        let within = (target - start) / (self.upto[i] - start).max(f32::MIN_POSITIVE);
        let (a, b, c) = (self.ring[0], self.ring[i + 1], self.ring[i + 2]);
        a.toward(b.toward(c, v), within.clamp(0.0, 1.0).sqrt())
    }
}
