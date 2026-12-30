use std::f64::consts::PI;

use glam::{DVec3, Vec3};

use super::cover;
use super::deck::{Deck, Marched};
use super::Veil;
use crate::sky::air::Dome;
use crate::sky::Air;

/// What clouds leave of a light, and of it unscattered.
#[derive(Clone, Copy)]
pub struct Left {
    pub whole: f64,
    pub straight: f64,
}

impl Left {
    pub const ALL: Self = Self {
        whole: 1.0,
        straight: 1.0,
    };
}

pub struct Lit<'a> {
    pub deck: Deck<'a>,
    /// From the decks higher up.
    pub over: Left,
    /// The sun or the moon, and its strength.
    pub light: (DVec3, f64),
    /// The radiance of the sky and of the ground.
    pub above: DVec3,
    pub below: DVec3,
    /// The air before its base and before its top, under each light.
    pub air: Vec<[Dome; 2]>,
}

/// The light between the clouds and the ground.
#[derive(Clone, Copy)]
pub struct Under {
    /// The share of the sun's.
    pub open: f64,
    /// What the clouds send about, the same every way.
    pub sent: DVec3,
}

/// Of the light bounced about in a cloud, what comes back out of a thick one.
const WHITE: f64 = 0.85;

impl Lit<'_> {
    /// None toward the ground.
    pub fn over(&self, air: &Air, under: &Under, view: DVec3) -> Option<Veil> {
        let ray = cover::ray(air, &self.deck, view)?;
        let [near, far] = [self.deck.base, self.deck.top()].map(f64::from);
        let [near, far] = [air.reach(view.y, near)?, air.reach(view.y, far)?];
        let light = self.light.0;
        let heights = (light.y, view.dot(light));
        let (_, up) = air.light_at((view.y, near + 0.3 * (far - near)), heights, 1.0);
        let level = DVec3::new(light.x, 0.0, light.z).normalize_or_zero();
        let there = level * (1.0 - up * up).max(0.0).sqrt() + DVec3::Y * up;
        let marched = self.deck.march(&ray, there.as_vec3());
        if marched.left >= 1.0 {
            return Some(Veil::CLEAR);
        }
        let distance = near + f64::from(marched.along) * (far - near);
        let hidden = 1.0 - marched.left;
        let clear = air.between(view.y, distance);
        let cloud = self.radiance(air, &marched, view, distance) * clear;
        let sent = under.sent * (1.0 - clear) * f64::from(hidden);
        let before = self.air.iter().map(|[base, top]| {
            let [base, top] = [base, top].map(|dome| dome.radiance(view));
            base.lerp(top, marched.along)
        });
        let before = before.sum::<Vec3>() * hidden * under.open as f32;
        Some(Veil {
            left: marched.left,
            light: (cloud + sent).as_vec3() + before,
        })
    }

    fn radiance(&self, air: &Air, marched: &Marched, view: DVec3, distance: f64) -> DVec3 {
        let (light, strength) = self.light;
        let cosine = view.dot(light);
        let (light, _) = air.light_at((view.y, distance), (light.y, cosine), strength);
        let once = f64::from(marched.once) * phase(cosine) * self.over.straight;
        let often = f64::from(marched.often) * WHITE / PI * self.over.whole;
        light * (once + often)
            + self.above * f64::from(marched.above)
            + self.below * f64::from(marched.below)
    }
}

/// Mostly forward, a cloud's bright rim at the sun, and a little back.
fn phase(cosine: f64) -> f64 {
    let lobe =
        |g: f64| (1.0 - g * g) / (4.0 * PI * (1.0 + g * g - 2.0 * g * cosine).sqrt().powi(3));
    0.75 * lobe(0.8) + 0.25 * lobe(-0.25)
}
