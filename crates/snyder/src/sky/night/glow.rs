use std::f64::consts::PI;

use glam::{DVec3, Vec3};
use rusty_core::color::luminance;

use super::gain::MOONLIT;

/// The upper air's own faint light: a dark site's 22 magnitudes to a square arcsecond.
pub const AIRGLOW: DVec3 = DVec3::new(1.7e-9, 2.0e-9, 2.1e-9);

/// A city's at the zenith as drawn at a moonlit night's gain, sodium and warm white lamps on dust.
const CITY: DVec3 = DVec3::new(0.018, 0.0115, 0.0065);
/// Times that added at the horizon, and how high up it dies, in radians.
const LOW: f64 = 4.0;
const LOW_HEIGHT: f64 = 0.2;

/// A cloud's over the zenith's: three to ten are measured.
const SENT_BACK: f64 = 4.0;

fn city(light_pollution: f64) -> DVec3 {
    CITY * light_pollution / MOONLIT
}

pub fn under_clouds(light_pollution: f64) -> DVec3 {
    city(light_pollution) * SENT_BACK
}

/// Whatever the hour.
pub struct Glow {
    airglow: DVec3,
    sent_back: DVec3,
    dip: f64,
    city: DVec3,
    ground: DVec3,
}

impl Glow {
    pub fn new(dip: f64, light_pollution: f64, ground: Vec3, let_down: f64) -> Self {
        Self {
            dip,
            city: city(light_pollution),
            airglow: AIRGLOW * let_down,
            sent_back: under_clouds(light_pollution) * (1.0 - let_down),
            ground: ground.as_dvec3(),
        }
    }

    /// A cloud leaves `left` of what is behind it, never a city's.
    pub fn radiance(&self, view: DVec3, left: f32) -> Vec3 {
        let over = view.y.clamp(-1.0, 1.0).asin() + self.dip;
        let light = if over >= 0.0 {
            AIRGLOW * f64::from(left) + self.city * (1.0 + LOW * (-over / LOW_HEIGHT).exp())
        } else {
            self.ground * self.mean()
        };
        light.as_vec3()
    }

    /// Its luminance on level ground, in the unit of [`crate::sky::Air::on_level_ground`].
    pub fn on_level_ground(&self) -> f64 {
        PI * f64::from(luminance(self.mean().as_vec3()))
    }

    /// Over the sky, weighed by the height it comes from: what a matt ground sees.
    fn mean(&self) -> DVec3 {
        self.airglow + self.city * (1.0 + LOW * 2.0 * LOW_HEIGHT * LOW_HEIGHT) + self.sent_back
    }
}
