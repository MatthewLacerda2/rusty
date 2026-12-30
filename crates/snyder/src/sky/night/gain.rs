use glam::DVec3;

use crate::sky::air::DISC_RADIUS;
use crate::sky::Air;

/// Where a high full moon, about 3.4e-6 on the ground, lights it at 0.05.
pub const NIGHT: f64 = 15_000.0;

/// The sun's depth in degrees at which the last of its light leaves the sky.
const NIGHTFALL: f64 = 18.0;

/// Degrees from the horizon seen up to the top of the sun; none while any of it shows.
pub fn sunk(air: &Air, sun: DVec3) -> f64 {
    let height = sun.y.clamp(-1.0, 1.0).asin();
    (-(height + air.dip() + DISC_RADIUS)).max(0.0).to_degrees()
}

/// What a bake is multiplied by, as an eye opens to the dark: 1 while the sun shows, then its
/// logarithm climbs in a smooth step to [`NIGHT`]'s at the end of twilight. It climbs slower
/// than twilight fades, so a later sky is a darker one.
pub fn gain(sunk: f64) -> f64 {
    let t = (sunk / NIGHTFALL).clamp(0.0, 1.0);
    NIGHT.powf(t * t * (3.0 - 2.0 * t))
}
