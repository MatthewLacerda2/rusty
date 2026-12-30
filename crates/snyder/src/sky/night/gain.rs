use glam::DVec3;

use super::glow::Glow;
use crate::sky::air::DISC_RADIUS;
use crate::sky::{Air, Almanac};

/// Where a high full moon, about 3.4e-6 on the ground, lights it at 0.05.
pub const MOONLIT: f64 = 15_000.0;

/// On level ground, its sky's light included.
const FULL_MOON: f64 = 3.5e-6;

/// Under 1, so a darker night still looks darker.
const ADAPTS: f64 = 0.78;

/// The sun's depth in degrees. Much deeper, the eye lags a dusk.
const NIGHTFALL: f64 = 12.0;

/// About the most a dusk's band, hundreds of times the ground, is drawn at.
const DAZZLES: f64 = 0.08;

/// 1 while any of the sun shows, then in a smooth step the eye's, held by the last band.
pub fn gain(air: &Air, almanac: &Almanac, glow: &Glow, let_down: f64) -> f64 {
    let t = (sunk(air, almanac.sun) / NIGHTFALL).clamp(0.0, 1.0);
    let opened = opened_to(light(air, almanac, glow, let_down)).powf(t * t * (3.0 - 2.0 * t)) - 1.0;
    1.0 + opened / (1.0 + opened * air.dusk_band(almanac.sun) * let_down / DAZZLES)
}

/// On the ground, all but the stars'.
pub fn light(air: &Air, almanac: &Almanac, glow: &Glow, let_down: f64) -> f64 {
    let moon = &almanac.moon;
    let through =
        air.on_level_ground(almanac.sun, 1.0) + air.on_level_ground(moon.direction, moon.strength);
    through * let_down + glow.on_level_ground()
}

pub fn opened_to(light: f64) -> f64 {
    MOONLIT * ((1.0 + FULL_MOON / light) / 2.0).powf(ADAPTS)
}

/// Degrees from the horizon seen up to the top of the sun; none while any of it shows.
pub fn sunk(air: &Air, sun: DVec3) -> f64 {
    let height = sun.y.clamp(-1.0, 1.0).asin();
    (-(height + air.dip() + DISC_RADIUS)).max(0.0).to_degrees()
}
