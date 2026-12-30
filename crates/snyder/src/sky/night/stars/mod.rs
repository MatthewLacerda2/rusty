//! The stars and bright planets as points: each spreads the light it has over the texels it
//! falls between, so a panorama of any size has as much of it.

mod catalogue;
mod color;
mod faint;
mod spread;

use glam::{DVec3, Vec3};

pub use catalogue::NAKED_EYE;

use crate::image_buf::Size;
use crate::sky::air::SUN_INTENSITY;
use crate::sky::astronomy::of_magnitude;
use crate::sky::{Air, Almanac, Planet};
use color::color;
use spread::spread;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Star {
    /// Right ascension and declination at J2000, in degrees.
    pub place: [f64; 2],
    pub magnitude: f64,
    /// B-V: under 0 blue, over 1 orange.
    pub color_index: f64,
}

/// What a star gives one texel.
#[derive(Clone, Copy, Debug)]
pub struct Splat {
    y: u32,
    pub x: u32,
    pub light: Vec3,
}

/// By row, then by column.
pub struct Stars(Vec<Splat>);

impl Stars {
    /// The `count` brightest, and the planets unless it is 0; `hidden` is a direction behind
    /// the moon.
    pub fn new(
        air: &Air,
        almanac: &Almanac,
        (count, seed): (u32, u64),
        size: Size,
        hidden: impl Fn(DVec3) -> bool,
    ) -> Self {
        let real = catalogue::brightest(count);
        let stars = real.chain(faint::past_the_catalogue(count, seed));
        let stars = stars.map(|star| {
            let [ra, dec] = star.place;
            (almanac.star(ra, dec), star.magnitude, star.color_index)
        });
        let planets = planets(almanac).into_iter().filter(|_| count > 0);
        let mut splats = Vec::new();
        for (direction, magnitude, color_index) in stars.chain(planets) {
            let through = air.through(direction.y.clamp(-1.0, 1.0).asin());
            if through == DVec3::ZERO || hidden(direction) {
                continue;
            }
            let light = color(color_index) * of_magnitude(magnitude) * SUN_INTENSITY;
            spread(direction, light * through, size, &mut splats);
        }
        splats.sort_by_key(|splat| (splat.y, splat.x));
        Self(splats)
    }

    pub fn row(&self, y: u32) -> &[Splat] {
        let first = self.0.partition_point(|splat| splat.y < y);
        let count = self.0[first..].partition_point(|splat| splat.y == y);
        &self.0[first..first + count]
    }
}

fn planets(almanac: &Almanac) -> [(DVec3, f64, f64); 4] {
    let seen = &almanac.planets;
    let as_star = |planet: Planet, color_index| (planet.direction, planet.magnitude, color_index);
    [
        as_star(seen.venus, 0.82),
        as_star(seen.mars, 1.36),
        as_star(seen.jupiter, 0.83),
        as_star(seen.saturn, 1.04),
    ]
}

#[cfg(test)]
mod tests;
