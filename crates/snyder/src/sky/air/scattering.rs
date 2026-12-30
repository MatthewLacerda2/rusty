use std::f64::consts::{FRAC_PI_2, PI};

use glam::DVec3;

use super::grid::{logarithm, signed_root, signed_square, Grid};
use super::medium::{climb, gathered, steps, to_ground, to_top, Medium, GROUND_KM, TOP_KM};
use super::transmittance::Transmittance;

/// The paper's multiple scattering: the light that has scattered twice or more at a point, taken
/// as even in every direction. Held as a logarithm: a dusk halves within a degree or so.
pub(super) struct Scattering(Grid<1>);

/// Heights tried over the horizon, and as many under it, each at `TURNS` bearings.
const RINGS: usize = 12;
const TURNS: usize = 6;
const STEPS: usize = 20;

impl Scattering {
    pub fn new(medium: &Medium, transmittance: &Transmittance) -> Self {
        Self(Grid::new(48, 20, |u, v| {
            let radius = GROUND_KM + 0.001 + (TOP_KM - GROUND_KM - 0.002) * v * v;
            let around = Point {
                medium,
                transmittance,
                radius,
                light_up: signed_square(u),
            };
            [logarithm(around.every_bounce())]
        }))
    }

    /// Finest with the light level and the point low.
    pub fn at(&self, radius: f64, light_up: f64) -> DVec3 {
        let v = ((radius - GROUND_KM) / (TOP_KM - GROUND_KM))
            .max(0.0)
            .sqrt();
        self.0.read(signed_root(light_up), v)[0].exp()
    }
}

struct Point<'a> {
    medium: &'a Medium,
    transmittance: &'a Transmittance,
    radius: f64,
    light_up: f64,
}

impl Point<'_> {
    /// The second bounce and all after it, a series, over half a circle: the other mirrors it.
    fn every_bounce(&self) -> DVec3 {
        let light_level = (1.0 - self.light_up * self.light_up).max(0.0).sqrt();
        let (mut second, mut share) = (DVec3::ZERO, DVec3::ZERO);
        let mut whole = 0.0;
        for (elevation, width) in self.rings() {
            let (up, level) = elevation.sin_cos();
            let weight = level * width;
            whole += weight * TURNS as f64;
            for turn in 0..TURNS {
                let turn = PI * (turn as f64 + 0.5) / TURNS as f64;
                let cosine = up * self.light_up + level * light_level * turn.cos();
                let (light, passed) = self.along(up, cosine);
                second += light * weight;
                share += passed * weight;
            }
        }
        second / whole / (DVec3::ONE - share / whole)
    }

    /// Closest at the horizon: its thin band gives a twilight.
    fn rings(&self) -> impl Iterator<Item = (f64, f64)> {
        let dip = (GROUND_KM / self.radius).acos();
        let over = steps(FRAC_PI_2 + dip, RINGS).map(move |(at, width)| (at - dip, width));
        let under = steps(FRAC_PI_2 - dip, RINGS).map(move |(at, width)| (-dip - at, width));
        over.chain(under)
    }

    /// Light scattered once toward the point, and what would come were the air evenly lit.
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
