use std::f64::consts::{FRAC_PI_2, PI};

use glam::{DVec3, Vec3};

use super::grid::Grid;
use super::medium::{climb, gathered, steps, to_ground, to_top, GROUND_KM};
use super::{Air, SUN_INTENSITY};

/// Every direction under one light: the sky, and below the horizon the lit ground through its
/// air. The light's own disc is not in it. The tables hold the light before the phase functions,
/// the only sharp part of a clear sky.
pub struct Dome {
    light: DVec3,
    scale: f64,
    /// The horizon's depth under level, in radians.
    dip: f64,
    above: Grid<3>,
    below: Grid<3>,
}

const STEPS: usize = 48;
const FORWARD: f64 = 0.8;

impl Dome {
    pub(super) fn new(air: &Air, light: DVec3, strength: f64) -> Self {
        let dip = (GROUND_KM / air.eye).acos();
        let table = |height: usize, elevation: fn(f64, f64) -> f64, skylight: Option<DVec3>| {
            Grid::new(49, height, |u, v| {
                gather(air, light.y, elevation(dip, v), u * PI, skylight)
            })
        };
        let mut dome = Self {
            light,
            scale: SUN_INTENSITY * strength,
            dip,
            above: table(96, |dip, v| (FRAC_PI_2 + dip) * v * v - dip, None),
            below: Grid::new(2, 2, |_, _| [DVec3::ZERO; 3]),
        };
        let skylight = dome.on_the_ground();
        dome.below = table(
            64,
            |dip, v| -dip - (FRAC_PI_2 - dip) * v * v,
            Some(skylight),
        );
        dome
    }

    /// Linear, in the unit of the engine's light intensity.
    pub fn radiance(&self, view: DVec3) -> Vec3 {
        (self.glance(view.normalize_or(DVec3::Y)) * self.scale).as_vec3()
    }

    fn glance(&self, view: DVec3) -> DVec3 {
        let [once, even] = self.bounces(view);
        once + even
    }

    pub(super) fn bounces(&self, view: DVec3) -> [DVec3; 2] {
        let elevation = view.y.clamp(-1.0, 1.0).asin();
        let side = view.x * self.light.z - view.z * self.light.x;
        let along = view.x * self.light.x + view.z * self.light.z;
        let azimuth = side.abs().atan2(along) / PI;
        let over = elevation + self.dip;
        let [rayleigh, mie, even] = if over >= 0.0 {
            self.above
                .read(azimuth, (over / (FRAC_PI_2 + self.dip)).sqrt())
        } else {
            self.below
                .read(azimuth, (-over / (FRAC_PI_2 - self.dip)).sqrt())
        };
        let cosine = view.dot(self.light);
        let once = rayleigh * rayleigh_phase(cosine) + mie * mie_phase(cosine);
        [once, even]
    }

    fn on_the_ground(&self) -> DVec3 {
        const SIDE: usize = 16;
        let middle = |i: usize| (i as f64 + 0.5) / SIDE as f64;
        let total: DVec3 = (0..SIDE * SIDE)
            .map(|i| {
                let up = middle(i / SIDE).sqrt();
                let level = (1.0 - up * up).sqrt();
                let (sin, cos) = (2.0 * PI * middle(i % SIDE)).sin_cos();
                self.glance(DVec3::new(level * cos, up, level * sin))
            })
            .sum();
        total * PI / (SIDE * SIDE) as f64
    }
}

/// Light scattered once by air and by dust, each without its phase, and the rest. A ray that ends
/// on the ground has a `skylight`.
fn gather(
    air: &Air,
    light_up: f64,
    elevation: f64,
    azimuth: f64,
    skylight: Option<DVec3>,
) -> [DVec3; 3] {
    let (up, level) = elevation.sin_cos();
    let cosine =
        up * light_up + level * (1.0 - light_up * light_up).max(0.0).sqrt() * azimuth.cos();
    let length = match skylight {
        // Grazing, a rounding may miss the ground: it is then as far as the horizon.
        Some(_) => to_ground(air.eye, up).unwrap_or(-air.eye * up),
        None => to_top(air.eye, up),
    };
    let (mut rayleigh, mut mie, mut even) = (DVec3::ZERO, DVec3::ZERO, DVec3::ZERO);
    let mut left = DVec3::ONE;
    for (at, step) in steps(length, STEPS) {
        let (radius, light_up) = climb(air.eye, up, at, cosine, light_up);
        let here = air.medium.at(radius);
        let share = left * gathered(DVec3::ONE, here.extinction, step);
        let lit = share * air.transmittance.light(radius, light_up);
        rayleigh += lit * here.rayleigh;
        mie += lit * here.mie;
        even += share * here.scattering() * air.scattering.at(radius, light_up);
        left *= (-here.extinction * step).exp();
    }
    if let Some(skylight) = skylight {
        let (radius, light_up) = climb(air.eye, up, length, cosine, light_up);
        let direct = air.transmittance.light(radius, light_up) * light_up.max(0.0);
        even += left * (direct + skylight) * air.medium.ground / PI;
    }
    [rayleigh, mie, even]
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
