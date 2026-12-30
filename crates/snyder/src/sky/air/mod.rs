//! Hillaire, *A Scalable and Production Ready Sky and Atmosphere Rendering Technique* (2020).
//! Lengths are km; light is over the sun's above the air.

mod clouds;
mod disc;
mod dome;
mod grid;
mod medium;
mod ray;
mod scattering;
mod skylight;
mod transmittance;

use glam::{DVec3, Vec3};
use rusty_core::color::luminance;

pub use disc::{toward, Disc, Patch};
pub use dome::Dome;

use medium::{dip, Medium, GROUND_KM};
use ray::{End, Tables};
use scattering::Scattering;
use skylight::Skylight;
use transmittance::Transmittance;

/// The one scale to the engine's light intensity: the sun above the air. A clear noon's is 1.4.
pub const SUN_INTENSITY: f64 = 1.5;

/// Radians, for the moon too.
pub(super) const DISC_RADIUS: f64 = 0.004_652;

pub struct Air {
    tables: Tables,
    skylight: Skylight,
    eye: f64,
}

/// The brightest channel of `color` is 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GroundLight {
    pub color: Vec3,
    pub intensity: f32,
}

impl Air {
    /// `altitude` in metres; `haze` times a clear day's dust; the `ground`'s colour.
    pub fn new(altitude: f64, haze: f64, ground: Vec3) -> Self {
        let haze = haze.max(0.0).clamp(0.0, 100.0);
        let ground = ground.as_dvec3().max(DVec3::ZERO).min(DVec3::ONE);
        let medium = Medium { haze, ground };
        let transmittance = Transmittance::new(&medium);
        let scattering = Scattering::new(&medium, &transmittance);
        let tables = Tables {
            medium,
            transmittance,
            scattering,
        };
        Self {
            skylight: Skylight::new(&tables),
            tables,
            eye: GROUND_KM + (altitude / 1000.0).max(0.001).clamp(0.001, 50.0),
        }
    }

    /// `light` points at the sun or moon; `strength` is over the sun's.
    pub fn dome(&self, light: DVec3, strength: f64) -> Dome {
        Dome::new(self, light.normalize_or(DVec3::Y), strength)
    }

    pub fn disc(&self, light: DVec3, strength: f64) -> Disc<'_> {
        Disc::new(self, light.normalize_or(DVec3::Y), strength)
    }

    /// By a height in radians.
    pub fn through(&self, height: f64) -> DVec3 {
        if height < -self.dip() {
            return DVec3::ZERO;
        }
        self.tables.transmittance.toward(self.eye, height.sin())
    }

    /// The horizon's depth under level, in radians.
    pub fn dip(&self) -> f64 {
        dip(self.eye)
    }

    /// Its and its sky's luminance at sea level.
    pub fn on_level_ground(&self, light: DVec3, strength: f64) -> f64 {
        f64::from(luminance(self.lit_ground(light, strength).as_vec3()))
    }

    fn lit_ground(&self, light: DVec3, strength: f64) -> DVec3 {
        let up = light.normalize_or(DVec3::NEG_Y).y;
        let given = self.shown(up.asin()) * up.max(0.0) + self.skylight.at(up);
        given * strength * SUN_INTENSITY
    }

    pub fn dusk_band(&self, light: DVec3) -> f64 {
        let light = light.normalize_or(DVec3::NEG_Y);
        let level = (1.0 - light.y * light.y).max(0.0).sqrt();
        let glance = |over: f64| {
            let up = over.to_radians() - self.dip();
            let [rayleigh, mie, even] = self.tables.gather(self.eye, light.y, up, 0.0, End::Space);
            let cosine = up.sin() * light.y + up.cos() * level;
            (ray::once(rayleigh, mie, cosine) + even).max_element()
        };
        [0.1, 1.0, 2.0].map(glance).into_iter().fold(0.0, f64::max) * SUN_INTENSITY
    }

    pub fn ground_light(&self, light: DVec3, strength: f64) -> GroundLight {
        let height = light.normalize_or(DVec3::NEG_Y).y.asin();
        let light = (self.shown(height) * strength * SUN_INTENSITY).as_vec3();
        let intensity = light.max_element();
        if intensity > 0.0 {
            GroundLight {
                color: light / intensity,
                intensity,
            }
        } else {
            GroundLight {
                color: Vec3::ONE,
                intensity: 0.0,
            }
        }
    }
}

#[cfg(test)]
mod bounce_tests;
#[cfg(test)]
mod dome_tests;
#[cfg(test)]
mod light_tests;
