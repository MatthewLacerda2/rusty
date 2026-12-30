use std::f64::consts::PI;

use glam::DVec3;

use super::grid::Grid;
use super::medium::{climb, gathered, steps, to_ground, to_top, Medium, GROUND_KM, TOP_KM};
use super::transmittance::Transmittance;

/// The paper's multiple scattering: the light that has scattered twice or more at a point, taken
/// as even in every direction.
pub(super) struct Scattering(Grid<1>);

/// Directions tried around a point, `TURNS` around the zenith at each of `RINGS` heights.
const RINGS: usize = 8;
const TURNS: usize = 8;
const STEPS: usize = 20;

impl Scattering {
    pub fn new(medium: &Medium, transmittance: &Transmittance) -> Self {
        Self(Grid::new(48, 20, |u, v| {
            let x = 2.0 * u - 1.0;
            let light_up = x * x.abs();
            let radius = GROUND_KM + 0.001 + (TOP_KM - GROUND_KM - 0.002) * v * v;
            let around = Point {
                medium,
                transmittance,
                radius,
                light_up,
            };
            [around.every_bounce()]
        }))
    }

    /// Finest where the light is near the horizon and the point near the ground.
    pub fn at(&self, radius: f64, light_up: f64) -> DVec3 {
        let u = 0.5 + 0.5 * light_up.signum() * light_up.abs().sqrt();
        let v = ((radius - GROUND_KM) / (TOP_KM - GROUND_KM))
            .max(0.0)
            .sqrt();
        self.0.read(u, v)[0]
    }
}

struct Point<'a> {
    medium: &'a Medium,
    transmittance: &'a Transmittance,
    radius: f64,
    light_up: f64,
}

impl Point<'_> {
    /// The second bounce, and the share each bounce hands to the next summed as a series.
    fn every_bounce(&self) -> DVec3 {
        let light_level = (1.0 - self.light_up * self.light_up).max(0.0).sqrt();
        let (mut second, mut share) = (DVec3::ZERO, DVec3::ZERO);
        for ring in 0..RINGS {
            let up = 1.0 - 2.0 * (ring as f64 + 0.5) / RINGS as f64;
            let level = (1.0 - up * up).sqrt();
            for turn in 0..TURNS {
                // Half a circle: the other half mirrors it.
                let turn = PI * (turn as f64 + 0.5) / TURNS as f64;
                let cosine = up * self.light_up + level * light_level * turn.cos();
                let (light, passed) = self.along(up, cosine);
                second += light;
                share += passed;
            }
        }
        let count = (RINGS * TURNS) as f64;
        second / count / (DVec3::ONE - share / count)
    }

    /// Light scattered once toward the point from one direction, and what would come from there
    /// were the air all evenly lit.
    fn along(&self, up: f64, cosine: f64) -> (DVec3, DVec3) {
        let ground = to_ground(self.radius, up);
        let length = ground.unwrap_or_else(|| to_top(self.radius, up));
        let (mut light, mut passed, mut left) = (DVec3::ZERO, DVec3::ZERO, DVec3::ONE);
        for (at, step) in steps(length, STEPS) {
            let (radius, light_up) = climb(self.radius, up, at, cosine, self.light_up);
            let air = self.medium.at(radius);
            let share = left * gathered(air.scattering(), air.extinction, step);
            light += share * self.transmittance.light(radius, light_up) / (4.0 * PI);
            passed += share;
            left *= (-air.extinction * step).exp();
        }
        if ground.is_some() {
            let (radius, light_up) = climb(self.radius, up, length, cosine, self.light_up);
            let lit = self.transmittance.light(radius, light_up) * light_up.max(0.0);
            light += left * lit * self.medium.ground / PI;
        }
        (light, passed)
    }
}
