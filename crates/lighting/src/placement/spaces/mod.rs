//! A level's rooms, corridors, streets and crossings: its open air, cut where it narrows.

mod air;
mod clearance;
mod columns;
mod cut;
mod flat;
mod inside;
mod lid;
mod merge;
mod openings;
mod outside;
mod part;
mod space;

use std::sync::Mutex;

use glam::{IVec3, Vec3};

use self::air::Air;
use self::columns::Columns;
pub use self::openings::Opening;
pub use self::outside::{Cut, Volume};
pub use self::space::Space;
use super::occupancy::{Occupancy, Solid};

/// Metres.
pub const CELL: f32 = 0.25;
/// Cells, 11 bytes each.
const MOST: usize = 64_000_000;
const COLUMNS: usize = 1 << 24;
const BLOCKS: usize = 1 << 25;
/// Metres: a disc this wide has no walls at its sides.
const WIDE: f32 = 16.0;
const NEAR: f32 = 4.0;
/// A street is 0.71 of its crossing's width, a corridor 0.85 of its turn's.
const NARROWS: f32 = 0.75;
/// How much a rise counts: one cut parts a gallery from its hall, one two low rooms at an arch.
const TALL: [f32; 2] = [1.0, 2.5];

pub struct Spaces {
    pub spaces: Vec<Space>,
    pub openings: Vec<Opening>,
    faces: Vec<Vec<usize>>,
    air: Air,
    label: Vec<u32>,
}

impl Spaces {
    /// The cell, in metres, grows until the level fits.
    pub fn find(solids: &[Solid], cell: f32) -> Option<Self> {
        Self::cut(solids, &Cut::of(cell))
    }

    pub fn cut(solids: &[Solid], cut: &Cut) -> Option<Self> {
        Self::capped(solids, cut, MOST)
    }

    fn capped(solids: &[Solid], cut: &Cut, most: usize) -> Option<Self> {
        let air = fitting(solids, cut.cell, most)?;
        let (air, mut label) = twice_cut(air);
        let cell = air.columns.frame.cell;
        if cut.least_space > 0.0 {
            let cells = (cut.least_space / cell.powi(3)).ceil() as u64;
            merge::small(&air, &mut label, cells);
        }
        let hand = outside::mark(&air, &mut label, cut.by_hand);
        let mut spaces = space::describe(&air, &mut label, hand);
        let least = (cut.least_opening * 0.5 / cell).max(1.0) * air::STEPS;
        let openings = openings::between(&air, &label, least);
        let (openings, faces) = openings.into_iter().unzip();
        clearance::across(&air, &label);
        space::widest(&air, &label, &mut spaces);
        Some(Self {
            spaces,
            openings,
            faces,
            air,
            label,
        })
    }

    pub fn cell(&self) -> f32 {
        self.air.columns.frame.cell
    }

    /// Its place in `spaces`.
    pub fn at(&self, p: Vec3) -> Option<usize> {
        let frame = &self.air.columns.frame;
        let at = ((p - frame.origin) / frame.cell).floor().as_ivec3();
        let label = self.label[self.air.cell(at.to_array())?];
        (label != cut::NONE).then_some(label as usize)
    }

    pub fn cells(&self) -> impl Iterator<Item = (Vec3, usize)> + '_ {
        (self.label.iter().enumerate())
            .filter(|(_, &l)| l != cut::NONE)
            .map(|(c, &l)| (self.air.centre(c), l as usize))
    }

    /// Each with a space it holds air of.
    pub fn cubes(&self, origin: Vec3, side: f32) -> Vec<(IVec3, usize)> {
        let all = Mutex::new(Vec::new());
        let blocks = self.label.chunks(air::CELLS).enumerate();
        share(blocks.collect(), |(block, label): (usize, &[u32])| {
            let mut own: Vec<(IVec3, usize)> = Vec::new();
            for (i, &l) in label.iter().enumerate().filter(|(_, &l)| l != cut::NONE) {
                let at = self.air.centre(block * air::CELLS + i);
                let one = (((at - origin) / side).floor().as_ivec3(), l as usize);
                if !own.contains(&one) {
                    own.push(one);
                }
            }
            all.lock()
                .unwrap_or_else(|e| e.into_inner())
                .append(&mut own);
        });
        let mut all = all.into_inner().unwrap_or_else(|e| e.into_inner());
        all.sort_unstable_by_key(|&(at, s)| (s, at.z, at.y, at.x));
        all.dedup();
        all
    }
}

fn twice_cut(air: Air) -> (Air, Vec<u32>) {
    let [low, high] = TALL;
    clearance::measure(&air, low);
    let cells = 0..air.clear.len();
    let mut label: Vec<u32> = cells.map(|c| u32::from(air.is_open(c))).collect();
    let up = flat::uphill(&air, low);
    let second = air.clone();
    let up_high = std::thread::scope(|s| {
        s.spawn(|| cut::cut(&air, &up, &mut label));
        clearance::measure(&second, high);
        flat::uphill(&second, high)
    });
    drop((air, up));
    cut::cut(&second, &up_high, &mut label);
    (second, label)
}

fn fitting(solids: &[Solid], cell: f32, most: usize) -> Option<Air> {
    let grid = |cell: f32| {
        let small = |[x, y, z]: [usize; 3]| {
            let flat = x.saturating_mul(z);
            flat <= COLUMNS && flat.saturating_mul(y) / air::CELLS <= BLOCKS
        };
        let mut frame = Occupancy::frame(solids, cell, small)?;
        frame.dims[1] += (NEAR / frame.cell).ceil() as usize;
        Some(Air::of(Columns::of(frame, solids)))
    };
    let all = Occupancy::frame(solids, cell, |_| true)?.dims;
    let mut cell = cell;
    if all.iter().fold(1usize, |n, &d| n.saturating_mul(d)) > most {
        // A city's grid.
        let coarse = grid(cell * 4.0)?;
        let grown = coarse.columns.frame.cell / cell;
        let need = coarse.cells() as f32 * grown.powi(3) / most as f32;
        cell *= need.cbrt().max(1.0);
    }
    loop {
        let air = grid(cell)?;
        if air.cells() <= most {
            return Some(air.stored());
        }
        cell = air.columns.frame.cell * 1.1;
    }
}

fn ratio(own: u16, wide: u16) -> bool {
    f32::from(own) < f32::from(wide) * NARROWS
}

/// On every core.
fn share<T: Send>(work: Vec<T>, f: impl Fn(T) + Sync) {
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    let work = Mutex::new(work.into_iter());
    let next = || work.lock().unwrap_or_else(|e| e.into_inner()).next();
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                while let Some(item) = next() {
                    f(item);
                }
            });
        }
    });
}

#[cfg(test)]
#[path = "tests/mod.rs"]
pub(super) mod tests;
