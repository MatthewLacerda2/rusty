use glam::{DVec3, Vec3};

use super::gain::NIGHT;

/// The upper air's own faint light: a dark site's 22 magnitudes to a square arcsecond.
const AIRGLOW: DVec3 = DVec3::new(1.7e-9, 2.0e-9, 2.1e-9);

/// A city's at the zenith as drawn at night, sodium and warm white lamps on dust.
const CITY: DVec3 = DVec3::new(0.018, 0.0115, 0.0065);
/// How many times that it gains at the horizon, and how high up that dies, in radians.
const LOW: f64 = 4.0;
const LOW_HEIGHT: f64 = 0.2;

/// Light the sky has whatever the hour, the same all round.
pub struct Glow {
    dip: f64,
    city: DVec3,
    ground: DVec3,
}

impl Glow {
    pub fn new(dip: f64, light_pollution: f64, ground: Vec3) -> Self {
        Self {
            dip,
            city: CITY * light_pollution / NIGHT,
            ground: ground.as_dvec3(),
        }
    }

    pub fn radiance(&self, view: DVec3) -> Vec3 {
        let over = view.y.clamp(-1.0, 1.0).asin() + self.dip;
        let light = if over >= 0.0 {
            AIRGLOW + self.city * (1.0 + LOW * (-over / LOW_HEIGHT).exp())
        } else {
            // A matt ground under this sky: its mean, weighed by the height it comes from.
            let low = LOW * 2.0 * LOW_HEIGHT * LOW_HEIGHT;
            self.ground * (AIRGLOW + self.city * (1.0 + low))
        };
        light.as_vec3()
    }
}
