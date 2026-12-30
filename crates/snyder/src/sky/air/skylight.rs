use std::f64::consts::{FRAC_PI_2, PI};

use glam::DVec3;

use super::grid::{logarithm, signed_root, signed_square, Grid};
use super::medium::{steps, GROUND_KM};
use super::ray::{once, End, Tables};

/// What the whole sky gives level ground at sea level, by the light's height there, as a logarithm.
pub(super) struct Skylight(Grid<1>);

const RINGS: usize = 8;
const TURNS: usize = 8;

impl Skylight {
    pub fn new(tables: &Tables) -> Self {
        Self(Grid::row(48, |u| {
            [logarithm(on_the_ground(tables, signed_square(u)))]
        }))
    }

    pub fn at(&self, light_up: f64) -> DVec3 {
        self.0.read(signed_root(light_up), 0.0)[0].exp()
    }
}

fn on_the_ground(tables: &Tables, light_up: f64) -> DVec3 {
    let light_level = (1.0 - light_up * light_up).max(0.0).sqrt();
    let (mut total, mut whole) = (DVec3::ZERO, 0.0);
    // Closest at the horizon, where a dusk is brightest.
    for (elevation, width) in steps(FRAC_PI_2, RINGS) {
        let (up, level) = elevation.sin_cos();
        let weight = up * level * width;
        whole += weight * TURNS as f64;
        for turn in 0..TURNS {
            // Half a circle: the other half mirrors it.
            let turn = PI * (turn as f64 + 0.5) / TURNS as f64;
            let [rayleigh, mie, even] =
                tables.gather(GROUND_KM + 0.001, light_up, elevation, turn, End::Space);
            let cosine = up * light_up + level * light_level * turn.cos();
            total += (once(rayleigh, mie, cosine) + even) * weight;
        }
    }
    total * PI / whole
}
