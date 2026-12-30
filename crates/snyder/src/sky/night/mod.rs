//! What a clear night has beside the sun's twilight: the moon and its sky, the stars and bright
//! planets, the Milky Way, and the glow of the air and of a city. All of it is true to scale and
//! always there: by day the sun's sky drowns it. `gain` is what lets it be seen.

mod face;
mod gain;
mod glow;
mod milky_way;
mod moon;
mod stars;

use glam::{DVec3, Vec3};

pub use glow::{under_clouds, AIRGLOW};
pub use stars::NAKED_EYE;

use super::air::{Dome, Patch, DISC_RADIUS};
use super::panorama::Options;
use super::{Air, Almanac};
use crate::image_buf::Size;
use glow::Glow;
use milky_way::MilkyWay;
use moon::MoonDisc;
use stars::{Splat, Stars};

pub struct Night<'a> {
    air: &'a Air,
    moonlit: Dome,
    moon: Option<MoonDisc<'a>>,
    stars: Stars,
    milky_way: Option<MilkyWay>,
    glow: Glow,
    let_down: f64,
}

/// One row of a panorama's texels.
pub struct Row<'a> {
    night: &'a Night<'a>,
    moon: Option<&'a MoonDisc<'a>>,
    milky_way: Option<(&'a MilkyWay, DVec3)>,
    stars: &'a [Splat],
}

impl<'a> Night<'a> {
    pub fn new(
        air: &'a Air,
        almanac: &Almanac,
        options: &Options,
        size: Size,
        let_down: f64,
    ) -> Self {
        let moon = &almanac.moon;
        let hides = |star: DVec3| {
            options.moon_disc && star.distance_squared(moon.direction) < DISC_RADIUS * DISC_RADIUS
        };
        let dark = options.stars > 0 && gain::sunk(air, almanac.sun) > 0.0;
        Self {
            air,
            moonlit: air.dome(moon.direction, moon.strength),
            moon: options.moon_disc.then(|| MoonDisc::new(air, almanac)),
            stars: Stars::new(air, almanac, (options.stars, options.seed), size, hides),
            milky_way: dark.then(|| MilkyWay::new(almanac.stars, options.seed)),
            glow: Glow::new(air.dip(), options.light_pollution, options.ground, let_down),
            let_down,
        }
    }

    /// The air's own light: all but what is behind it.
    pub fn air(&self, view: DVec3, left: f32) -> Vec3 {
        self.moonlit.radiance(view) * left + self.glow.radiance(view, left)
    }

    /// What the bake is multiplied by when no option says.
    pub fn gain(&self, almanac: &Almanac) -> f64 {
        gain::gain(self.air, almanac, &self.glow, self.let_down)
    }

    pub fn row(&self, y: u32, down: [f64; 2]) -> Row<'_> {
        let height = std::f64::consts::FRAC_PI_2 - (down[0] + down[1]) / 2.0;
        let through = self.air.through(height);
        let seen = self.milky_way.as_ref().filter(|_| through != DVec3::ZERO);
        Row {
            night: self,
            moon: self.moon.as_ref().filter(|moon| moon.reaches(down)),
            milky_way: seen.map(|milky_way| (milky_way, through)),
            stars: self.stars.row(y),
        }
    }
}

impl Row<'_> {
    /// Linear, in the unit of [`Dome::radiance`], of which a cloud leaves `left`.
    pub fn at(&self, x: u32, view: DVec3, patch: &Patch, left: f32) -> Vec3 {
        let mut light = self.night.air(view, left);
        if left <= 0.0 {
            return light;
        }
        if let Some((milky_way, through)) = self.milky_way {
            light += (milky_way.radiance(view) * through).as_vec3() * left;
        }
        if let Some(moon) = self.moon {
            light += moon.over(patch).as_vec3() * left;
        }
        let first = self.stars.partition_point(|star| star.x < x);
        let here = self.stars[first..].iter().take_while(|star| star.x == x);
        light + here.map(|star| star.light).sum::<Vec3>() * left
    }
}

#[cfg(test)]
mod gain_tests;
#[cfg(test)]
mod glow_tests;
#[cfg(test)]
mod milky_way_tests;
#[cfg(test)]
mod moon_tests;
