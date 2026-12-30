use glam::DVec3;

use super::glow::Glow;
use crate::sky::air::DISC_RADIUS;
use crate::sky::{Air, Almanac};

/// Where a high full moon, about 3.4e-6 on the ground, lights it at 0.05.
pub const MOONLIT: f64 = 15_000.0;

/// All it gives level ground, its sky's light included.
const FULL_MOON: f64 = 3.5e-6;

/// Under 1, so a darker night still looks darker.
const ADAPTS: f64 = 0.78;

/// The sun's depth in degrees. Much deeper, and the eye lags so far behind a dusk that the
/// night after it is brighter.
const NIGHTFALL: f64 = 12.0;

/// 1 while any of the sun shows, then in a smooth step the eye's, [`opened_to`] the light there is.
pub fn gain(air: &Air, almanac: &Almanac, glow: &Glow) -> f64 {
    let t = (sunk(air, almanac.sun) / NIGHTFALL).clamp(0.0, 1.0);
    opened_to(light(air, almanac, glow)).powf(t * t * (3.0 - 2.0 * t))
}

/// On level ground, all but the stars'.
pub fn light(air: &Air, almanac: &Almanac, glow: &Glow) -> f64 {
    let moon = &almanac.moon;
    air.on_level_ground(almanac.sun, 1.0)
        + air.on_level_ground(moon.direction, moon.strength)
        + glow.on_level_ground()
}

pub fn opened_to(light: f64) -> f64 {
    MOONLIT * ((1.0 + FULL_MOON / light) / 2.0).powf(ADAPTS)
}

/// Degrees from the horizon seen up to the top of the sun; none while any of it shows.
pub fn sunk(air: &Air, sun: DVec3) -> f64 {
    let height = sun.y.clamp(-1.0, 1.0).asin();
    (-(height + air.dip() + DISC_RADIUS)).max(0.0).to_degrees()
}
