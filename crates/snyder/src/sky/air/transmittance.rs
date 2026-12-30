use std::f64::consts::PI;

use glam::DVec3;

use super::grid::Grid;
use super::medium::{climb, dip, steps, to_top, Medium, GROUND_KM, TOP_KM};
use super::DISC_RADIUS;

/// What is left of light after the air between a point and space, laid out as Bruneton and
/// Neyret's table: by the distance to the horizon and the distance to the top.
/// It holds the logarithm, which bends less between nodes.
pub(super) struct Transmittance(Grid<1>);

const STEPS: usize = 100;

impl Transmittance {
    pub fn new(medium: &Medium) -> Self {
        Self(Grid::new(128, 96, |u, v| {
            let (radius, up) = place(u, v);
            // A ray that dips is two that climb from its lowest point, where the air is thickest.
            let down = (-radius * up).max(0.0);
            let lowest = climb(radius, up, down, 0.0, 0.0).0;
            let rise = |length| {
                steps(length, STEPS)
                    .map(|(at, step)| {
                        let (there, _) = climb(lowest, up.max(0.0), at, 0.0, 0.0);
                        medium.at(there).extinction * step
                    })
                    .sum::<DVec3>()
            };
            let depth = rise(down) + rise(to_top(lowest, up.max(0.0)));
            [-depth]
        }))
    }

    /// Toward space; a direction under the horizon reads as the horizon's.
    pub fn toward(&self, radius: f64, up: f64) -> DVec3 {
        let (horizon, reach) = spans(radius);
        let (near, far) = (TOP_KM - radius, horizon + reach);
        let level = -horizon / radius;
        let u = (to_top(radius, up.max(level)) - near) / (far - near);
        self.0.read(u, horizon / reach)[0].exp()
    }

    /// Light from a sun or moon there, dimmed too as the Earth covers its disc.
    pub fn light(&self, radius: f64, up: f64) -> DVec3 {
        match share_risen(up.asin() + dip(radius)) {
            0.0 => DVec3::ZERO,
            shown => self.toward(radius, up) * shown,
        }
    }
}

fn share_risen(over_horizon: f64) -> f64 {
    let x = (over_horizon / DISC_RADIUS).clamp(-1.0, 1.0);
    0.5 + (x * (1.0 - x * x).sqrt() + x.asin()) / PI
}

/// To the horizon from `radius`, and from the horizon to the top of the air.
fn spans(radius: f64) -> (f64, f64) {
    let ground = GROUND_KM * GROUND_KM;
    let horizon = (radius * radius - ground).max(0.0).sqrt();
    (horizon, (TOP_KM * TOP_KM - ground).sqrt())
}

fn place(u: f64, v: f64) -> (f64, f64) {
    let reach = spans(GROUND_KM).1;
    let horizon = v * reach;
    let radius = horizon.hypot(GROUND_KM).min(TOP_KM);
    let near = TOP_KM - radius;
    let length = near + u * (horizon + reach - near);
    if length <= 0.0 {
        return (radius, 1.0);
    }
    let up = (TOP_KM * TOP_KM - radius * radius - length * length) / (2.0 * radius * length);
    (radius, up.clamp(-1.0, 1.0))
}
