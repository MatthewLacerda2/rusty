//! A pure function of the seed, the ground and the settings, never the entity.

use glam::{Vec2, Vec3};

use super::mask::Mask;
use super::paint::Paint;
use super::surface::{inside, CellAt, Corner, Surface};
use rusty_components::GrassRendererComponent;

/// Read by `unpacked` in `forward/grass.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct Clump {
    /// From the entity's position.
    pub at: [f32; 3],
    /// Low half: its turn about the vertical. High: its size over [`SIZE_CAP`].
    pub turn_size: u32,
    pub lightmap_uv: u32,
    /// The ground's, each channel's square root in 8 bits.
    pub colour: u32,
    /// The ground's x and z, 16 bits each: it faces up.
    pub normal: u32,
    /// The share that outlasts it, of 65535.
    pub rank: u32,
}

/// The largest setting, varied to its full: `CLUMP_SIZE_CAP` in `forward/grass.wgsl`.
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

pub(super) fn sow(
    (surface, cell): (&Surface, CellAt),
    sowing: &Sowing,
    (mask, paint): (&Mask, &Paint),
) -> Vec<Clump> {
    let mut clumps: Vec<(f32, Clump)> = Vec::new();
    for (tri, corners) in surface.triangles(cell) {
        let patch = Patch::new(inside(corners, cell));
        let mut dice = Dice::new(sowing.seed, cell, tri);
        // A part of a clump grows by chance, so small triangles add up.
        let count = (patch.area * sowing.density + dice.roll()) as usize;
        let from = [dice.roll(), dice.roll()];
        let start = dice.roll();
        for k in 0..count {
            if clumps.len() >= MOST {
                return ranked(clumps);
            }
            let at = patch.point(spread(from[0], k, 0), spread(from[1], k, 1));
            let (turn, size, chance) = (dice.roll(), dice.roll(), dice.roll());
            if chance < mask.at(&at) {
                let order = (k as f32 + start) / count as f32;
                clumps.push((order, sowing.clump(&at, paint.at(tri, &at), (turn, size))));
            }
        }
    }
    ranked(clumps)
}

fn ranked(mut clumps: Vec<(f32, Clump)>) -> Vec<Clump> {
    clumps.sort_by(|a, b| a.0.total_cmp(&b.0));
    let all = clumps.len() as f32;
    let ranked = clumps.into_iter().enumerate();
    ranked
        .map(|(i, (_, clump))| Clump {
            rank: half((i as f32 + 0.5) / all),
            ..clump
        })
        .collect()
}

fn half(v: f32) -> u32 {
    (v.clamp(0.0, 1.0) * 65535.0).round() as u32
}

fn halves(v: Vec2) -> u32 {
    half(v.x) | half(v.y) << 16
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

    fn clump(&self, at: &Corner, colour: Vec3, (turn, size): (f32, f32)) -> Clump {
        let size = self.size * (1.0 + self.size_variation * (size * 2.0 - 1.0));
        let root = |c: f32| (c.clamp(0.0, 1.0).sqrt() * 255.0).round() as u8;
        let [r, g, b] = colour.to_array().map(root);
        let up = at.normal.try_normalize().unwrap_or(Vec3::Y);
        let signed = |v: f32| (v * 32767.0).round() as i16 as u16;
        Clump {
            at: at.at.to_array(),
            turn_size: halves(Vec2::new(turn, size / SIZE_CAP)),
            lightmap_uv: halves(at.lightmap_uv),
            colour: u32::from_le_bytes([r, g, b, 0]),
            normal: u32::from(signed(up.x)) | u32::from(signed(up.z)) << 16,
            rank: 0,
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
