use std::f64::consts::{FRAC_PI_2, PI};

use glam::{DVec3, Vec3};

use super::grid::Grid;
use super::medium::GROUND_KM;
use super::ray::once;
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

impl Dome {
    pub(super) fn new(air: &Air, light: DVec3, strength: f64) -> Self {
        let dip = (GROUND_KM / air.eye).acos();
        let table = |height: usize, elevation: fn(f64, f64) -> f64, skylight| {
            Grid::new(49, height, |u, v| {
                air.tables
                    .gather(air.eye, light.y, elevation(dip, v), u * PI, skylight)
            })
        };
        Self {
            light,
            scale: SUN_INTENSITY * strength,
            dip,
            above: table(96, |dip, v| (FRAC_PI_2 + dip) * v * v - dip, None),
            below: table(
                64,
                |dip, v| -dip - (FRAC_PI_2 - dip) * v * v,
                Some(&air.skylight),
            ),
        }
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
        [once(rayleigh, mie, view.dot(self.light)), even]
    }
}
