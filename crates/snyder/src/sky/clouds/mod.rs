//! Up to three decks of noise, marched along each view and lit by the sun or moon, the sky, the
//! ground and a city.

mod cover;
mod deck;
mod field;
mod kind;
mod lit;
mod row;
mod volume;
mod walk;

use std::f64::consts::PI;

use glam::{DVec3, Vec3};

pub use field::Noises;
pub use kind::{CloudType, Mix, Name};
pub use row::Row;

use super::night::AIRGLOW;
use super::{Air, Almanac};
use deck::Deck;
use kind::KINDS;
use lit::{Left, Lit, Under};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Asked {
    pub cover: f64,
    /// As [`CloudType::shares`].
    pub shares: [f64; 3],
    pub darkness: f64,
    pub seed: u64,
    /// The panorama's rows.
    pub rows: u32,
    pub ground: Vec3,
    /// The radiance of a cloud lit by one.
    pub city: DVec3,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Veil {
    /// Of what is behind.
    pub left: f32,
    pub light: Vec3,
}

impl Veil {
    pub const CLEAR: Self = Self {
        left: 1.0,
        light: Vec3::ZERO,
    };
}

pub struct Clouds<'a> {
    air: &'a Air,
    /// The lowest first.
    decks: Vec<Lit<'a>>,
    under: Under,
    /// Of the sky's light.
    pub let_down: f64,
}

impl<'a> Clouds<'a> {
    pub fn new(air: &'a Air, almanac: &Almanac, asked: &Asked, noises: &'a Noises) -> Self {
        let mut decks = decks(asked, noises);
        cover::set(air, &mut decks, asked.cover);

        let moon = &almanac.moon;
        let bodies = [(almanac.sun, 1.0), (moon.direction, moon.strength)];
        let both = |light: fn(&Air, DVec3, f64) -> DVec3| {
            let sum: DVec3 = bodies
                .iter()
                .map(|&(at, strong)| light(air, at, strong))
                .sum();
            sum / PI + AIRGLOW
        };
        let (sky, ground) = (both(Air::skylight), both(Air::daylight));
        let seen = if almanac.sun.y < 0.0 { 2 } else { 1 };
        let mut over = Left::ALL;
        let mut lit = Vec::new();
        for (deck, _) in decks.into_iter().rev() {
            let heights = [deck.base, deck.top()].map(f64::from);
            // Set for the ground, the sun may light a cloud.
            let given = bodies.map(|(at, strong)| {
                let (light, _) = air.light_at((1.0, heights[0]), (at.y, at.y), strong);
                light.max_element()
            });
            let below = cover::let_down(air, &deck);
            let domes = bodies
                .iter()
                .take(seen)
                .map(|&(at, strong)| heights.map(|height| air.dome_under(at, strong, height)));
            lit.push(Lit {
                over,
                light: bodies[usize::from(given[1] > given[0])],
                above: sky * over.whole,
                below: DVec3::ZERO,
                air: domes.collect(),
                deck,
            });
            // Two decks are one as deep as both.
            over.whole = 1.0 / (1.0 / over.whole + 1.0 / below.whole - 1.0);
            over.straight *= below.straight;
        }
        let below = ground * over.whole * asked.ground.as_dvec3() + asked.city;
        lit.iter_mut().for_each(|deck| deck.below = below);
        lit.reverse();
        Self {
            air,
            decks: lit,
            under: Under {
                open: over.straight,
                sent: ground * (over.whole - over.straight),
            },
            let_down: over.whole,
        }
    }

    pub fn over(&self, view: DVec3) -> Veil {
        let mut veil = Veil::CLEAR;
        for deck in &self.decks {
            let Some(seen) = deck.over(self.air, &self.under, view) else {
                veil.left = self.let_down as f32;
                break;
            };
            veil.light += veil.left * seen.light;
            veil.left *= seen.left;
            if veil.left <= 0.0 {
                break;
            }
        }
        veil
    }

    /// What comes unscattered from a few degrees round a light, so one small cloud across it does
    /// not put a scene in the dark.
    pub fn straight(&self, light: DVec3) -> f64 {
        const ROUND: f64 = 0.055;
        let x = light.any_orthonormal_vector();
        let z = light.cross(x);
        let depth = |view: DVec3| -> Option<f32> {
            let through = |lit: &Lit| Some(lit.deck.depth(&cover::ray(self.air, &lit.deck, view)?));
            self.decks.iter().map(through).sum()
        };
        let round =
            cover::spiral(96, 0.0).map(|at| (light + (x * at.x + z * at.z) * ROUND).normalize());
        let left: Vec<_> = round
            .filter_map(depth)
            .map(|depth| f64::from((-depth).exp()))
            .collect();
        if left.is_empty() {
            return self.let_down;
        }
        left.iter().sum::<f64>() / left.len() as f64
    }
}

/// Each with its share, the lowest first.
fn decks<'a>(asked: &Asked, noises: &'a Noises) -> Vec<(Deck<'a>, f64)> {
    let steps = (asked.rows as f32 / 64.0).clamp(24.0, 32.0);
    let kinds = KINDS.iter().zip(asked.shares);
    let kinds = kinds.filter(|(_, share)| *share > 0.0);
    let deck = |kind| Deck::new(kind, noises, (asked.darkness, asked.seed), steps);
    kinds.map(|(kind, share)| (deck(kind), share)).collect()
}

#[cfg(test)]
mod tests;
