use std::f64::consts::PI;

use glam::DVec3;

use super::medium::{climb, gathered, steps, to_ground, to_shell, to_top, Medium};
use super::scattering::Scattering;
use super::skylight::Skylight;
use super::transmittance::Transmittance;

const STEPS: usize = 48;
const FORWARD: f64 = 0.8;

#[derive(Clone, Copy)]
pub(super) enum End<'a> {
    Space,
    /// A shell over the eye, by its radius.
    Shell(f64),
    Ground(&'a Skylight),
}

pub(super) struct Tables {
    pub medium: Medium,
    pub transmittance: Transmittance,
    pub scattering: Scattering,
}

impl Tables {
    /// Light scattered once by air and by dust, each without its phase, and the rest.
    pub fn gather(
        &self,
        eye: f64,
        light_up: f64,
        elevation: f64,
        azimuth: f64,
        end: End,
    ) -> [DVec3; 3] {
        let (up, level) = elevation.sin_cos();
        let cosine =
            up * light_up + level * (1.0 - light_up * light_up).max(0.0).sqrt() * azimuth.cos();
        let length = match end {
            // Grazing, a rounding may miss the ground: it is then as far as the horizon.
            End::Ground(_) => to_ground(eye, up).unwrap_or(-eye * up),
            End::Shell(radius) => to_shell(eye, up, radius),
            End::Space => to_top(eye, up),
        };
        let (mut rayleigh, mut mie, mut even) = (DVec3::ZERO, DVec3::ZERO, DVec3::ZERO);
        let mut left = DVec3::ONE;
        for (at, step) in steps(length, STEPS) {
            let (radius, light_up) = climb(eye, up, at, cosine, light_up);
            let here = self.medium.at(radius);
            let share = left * gathered(DVec3::ONE, here.extinction, step);
            let lit = share * self.transmittance.light(radius, light_up);
            rayleigh += lit * here.rayleigh;
            mie += lit * here.mie;
            even += share * here.scattering() * self.scattering.at(radius, light_up);
            left *= (-here.extinction * step).exp();
        }
        if let End::Ground(skylight) = end {
            let (radius, light_up) = climb(eye, up, length, cosine, light_up);
            let direct = self.transmittance.light(radius, light_up) * light_up.max(0.0);
            even += left * (direct + skylight.at(light_up)) * self.medium.ground / PI;
        }
        [rayleigh, mie, even]
    }
}

/// Light scattered once, `cosine` being between the view and the light.
pub(super) fn once(rayleigh: DVec3, mie: DVec3, cosine: f64) -> DVec3 {
    rayleigh * rayleigh_phase(cosine) + mie * mie_phase(cosine)
}

fn rayleigh_phase(cosine: f64) -> f64 {
    3.0 / (16.0 * PI) * (1.0 + cosine * cosine)
}

/// Cornette-Shanks.
fn mie_phase(cosine: f64) -> f64 {
    let g2 = FORWARD * FORWARD;
    let spread = 1.0 + g2 - 2.0 * FORWARD * cosine;
    3.0 / (8.0 * PI) * (1.0 - g2) * (1.0 + cosine * cosine) / ((2.0 + g2) * spread * spread.sqrt())
}
