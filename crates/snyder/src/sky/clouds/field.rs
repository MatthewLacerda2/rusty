use std::f32::consts::TAU;

use glam::{Vec2, Vec3};

use super::kind::Kind;
use super::volume::{Billows, Hills, CELLS};
use crate::hash::unit2;

pub struct Noises {
    billows: Billows,
    hills: Hills,
}

impl Noises {
    pub fn new() -> Self {
        Self {
            billows: Billows::new(),
            hills: Hills::new(),
        }
    }
}

pub struct Field<'a> {
    kind: &'a Kind,
    noises: &'a Noises,
    pub thick: f32,
    pub extinction: f32,
    /// The more, the more of the sky it covers.
    pub bias: f32,
    /// Per km: two sizes of cloud whose tiles never line up again.
    turns: [Vec2; 2],
    from: Vec3,
}

/// The larger clouds' size over the smaller's, and their weight.
const LARGER: f32 = 2.618;
const LARGE: f32 = 0.35;
/// Of the thickness, a flat base's.
const FOOT: f32 = 0.12;
const DEEPEST: f32 = 0.5;
/// About its room's change over two steps.
const NEAR: f32 = 0.3;

impl<'a> Field<'a> {
    pub fn new(kind: &'a Kind, noises: &'a Noises, darkness: f32, seed: u64) -> Self {
        let pick = |[light, dark]: [f32; 2]| light + (dark - light) * darkness;
        let salted = |channel| unit2(kind.base.to_bits().into(), 0, channel, seed ^ 0x636c);
        let turn = salted(0) * TAU;
        let tile = kind.cell * CELLS;
        Self {
            kind,
            noises,
            thick: pick(kind.thick),
            extinction: pick(kind.extinction),
            bias: 0.0,
            turns: [
                Vec2::from_angle(turn) / tile,
                Vec2::from_angle(turn + 0.6) / (tile * LARGER),
            ],
            from: Vec3::new(salted(1), salted(2), salted(3)) * 50.0 + 200.0,
        }
    }

    /// The biases that leave no cloud and no hole.
    pub fn extremes(&self) -> [f32; 2] {
        let most = 1.0 + LARGE + self.kind.lumpy;
        [-most, most + DEEPEST]
    }

    /// The same all the way up; none where no cloud is near.
    #[inline(always)]
    pub fn hills(&self, at: Vec3) -> Option<Hill> {
        let room = self.bias - self.kind.taper * at.y + NEAR + self.kind.lumpy;
        if room + 1.0 + LARGE <= 0.0 {
            return None;
        }
        let read = |size: usize| {
            let across = self.turns[size].rotate(Vec2::new(at.x, at.z));
            let across = across / Vec2::new(self.kind.stretch, 1.0);
            self.noises.hills.read(across + self.from.truncate())
        };
        let small = read(0);
        if room + small + LARGE <= 0.0 {
            return None;
        }
        let whole = small + LARGE * read(1);
        (room + whole > 0.0).then_some(Hill {
            whole,
            top: ((self.bias + whole) / self.kind.taper).clamp(0.0, 1.0),
            patch: 1.0 + self.kind.patchy * small,
        })
    }

    /// About 0 to 1. `at.y` is the share of the way up. `fine` frays its edge.
    #[inline(always)]
    pub fn density(&self, at: Vec3, hill: Hill, fine: bool) -> f32 {
        let y = at.y;
        if !(0.0..=1.0).contains(&y) {
            return 0.0;
        }
        let foot = (1.0 - y / FOOT).max(0.0);
        let lid = (y - 0.9).max(0.0) * 10.0;
        let mut room = self.bias - self.kind.taper * (y + foot + lid) + hill.whole;
        if room + self.kind.lumpy <= 0.0 {
            return 0.0;
        }
        let point = Vec3::new(at.x, y * self.thick, at.z);
        let lumps = point / (self.kind.lump * CELLS) + self.from;
        room += self.kind.lumpy * self.noises.billows.read(lumps);
        if room <= 0.0 {
            return 0.0;
        }
        if fine && room < self.kind.soft {
            let edge = 1.0 - room / self.kind.soft;
            let frays = Vec3::new(lumps.x + 0.7 * lumps.z, lumps.y, lumps.z - 0.7 * lumps.x) * 5.3;
            let small = self.noises.billows.read(frays);
            let least = self.noises.billows.read(frays * 4.7);
            room -= self.kind.frayed * edge * (0.65 - 0.4 * small - 0.25 * least);
        }
        (room / self.kind.soft).clamp(0.0, 1.0) * hill.patch
    }
}

#[derive(Clone, Copy)]
pub struct Hill {
    whole: f32,
    /// How far up it goes, before its lumps.
    pub top: f32,
    patch: f32,
}
