//! Fixed rays bounce in each zone, and what they meet is averaged.

use glam::Vec3;

use rusty_acoustics::Echo;
use rusty_lighting::placement::spaces::Spaces;
use rusty_lighting::placement::{Met, Solid, Walls};

const STARTS: usize = 32;
const RAYS: usize = 32;
const BOUNCES: usize = 8;
/// Metres off a surface a ray leaves from.
const OFF: f32 = 1e-3;
/// Cells from a zone's air to its walls, at most.
const EDGE: f32 = 2.0;
/// Two a direction.
const PRIMES: [u32; 2 * (BOUNCES + 1)] = [
    2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37, 41, 43, 47, 53, 59, 61,
];

pub(super) struct Surfaces {
    pub walls: Walls,
    /// Of each solid, `0..1`.
    pub absorbs: Vec<f32>,
}

impl Surfaces {
    pub fn of(solids: &[Solid], absorbs: Vec<f32>) -> Self {
        let walls = Walls::of(solids);
        Self { walls, absorbs }
    }
}

/// Per space, places spread evenly over its air.
pub(super) fn starts(spaces: &Spaces) -> Vec<Vec<Vec3>> {
    let cells = |volume: f32| (volume / spaces.cell().powi(3)).round() as usize;
    let steps: Vec<usize> = (spaces.spaces.iter())
        .map(|s| cells(s.volume).div_ceil(STARTS).max(1))
        .collect();
    let mut met = vec![0; steps.len()];
    let mut out = vec![Vec::new(); steps.len()];
    for (at, s) in spaces.cells() {
        if met[s] % steps[s] == steps[s] / 2 {
            out[s].push(at);
        }
        met[s] += 1;
    }
    out
}

pub(super) struct Room<'a> {
    pub spaces: &'a Spaces,
    pub space: usize,
    /// Per space, its zone.
    pub zones: &'a [Option<u32>],
}

impl Room<'_> {
    /// Metres along a ray to where it leaves by an opening or to the sky, under `most`.
    fn leaves(&self, from: Vec3, way: Vec3, most: f32) -> Option<f32> {
        let cell = self.spaces.cell();
        let own = &self.spaces.spaces[self.space];
        let (lo, hi) = (own.min - cell * EDGE, own.max + cell * EDGE);
        let to = Vec3::select(way.cmpgt(Vec3::ZERO), hi - from, lo - from);
        let out = Vec3::select(way.abs().cmpgt(Vec3::splat(1e-9)), to / way, Vec3::MAX);
        let edge = out.min_element().max(0.0);
        let steps = (edge.min(most) / cell) as usize;
        let other = |&far: &f32| {
            let there = self.spaces.at(from + way * far);
            there.is_some_and(|s| s != self.space && self.zones[s].is_some())
        };
        let across = (1..=steps).map(|k| k as f32 * cell).find(other);
        across.or((edge < most).then_some(edge))
    }

    fn meets(&self, surfaces: &Surfaces, from: Vec3, way: Vec3) -> Option<Met> {
        let met = surfaces.walls.first(from, way, f32::MAX)?;
        self.leaves(from, way, met.far).is_none().then_some(met)
    }

    pub fn echo(&self, surfaces: &Surfaces, starts: &[Vec3]) -> Echo {
        let (mut taken, mut hits) = (0.0_f64, 0_u32);
        let (mut length, mut ways) = (0.0_f64, 0_u32);
        for ray in 0..starts.len() * RAYS {
            let turn = |k: usize| {
                let n = ray as u32 + 1;
                [fraction(n, PRIMES[2 * k]), fraction(n, PRIMES[2 * k + 1])]
            };
            let mut from = starts[ray / RAYS];
            let mut way = anywhere(turn(0));
            for bounce in 0..=BOUNCES {
                let met = self.meets(surfaces, from, way);
                hits += 1;
                // The first way starts in the air, not on a surface.
                ways += u32::from(bounce > 0);
                let Some(met) = met else {
                    taken += 1.0;
                    break;
                };
                taken += f64::from(surfaces.absorbs[met.solid]);
                if bounce > 0 {
                    length += f64::from(met.far);
                }
                if bounce < BOUNCES {
                    from += way * met.far + met.normal * OFF;
                    way = scattered(met.normal, turn(bounce + 1));
                }
            }
        }
        if hits == 0 || ways == 0 {
            return Echo::default();
        }
        Echo {
            length: (length / f64::from(ways)) as f32,
            absorption: ((taken / f64::from(hits)) as f32).clamp(0.0, 1.0),
        }
    }
}

/// Halton's sequence.
fn fraction(mut n: u32, base: u32) -> f32 {
    let (mut out, mut part) = (0.0, 1.0);
    while n > 0 {
        part /= base as f32;
        out += part * (n % base) as f32;
        n /= base;
    }
    out
}

fn anywhere([u, v]: [f32; 2]) -> Vec3 {
    let y = 1.0 - 2.0 * u;
    let (sin, cos) = (std::f32::consts::TAU * v).sin_cos();
    let out = (1.0 - y * y).max(0.0).sqrt();
    Vec3::new(out * cos, y, out * sin)
}

/// As likely as its cosine to the normal.
fn scattered(normal: Vec3, turn: [f32; 2]) -> Vec3 {
    let way = (normal + anywhere(turn)).normalize_or_zero();
    if way == Vec3::ZERO {
        normal
    } else {
        way
    }
}
