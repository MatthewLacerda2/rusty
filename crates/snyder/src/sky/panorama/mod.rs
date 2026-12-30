//! A clear sky as a 2:1 panorama, and the light that goes with it.

mod file;
mod lights;
mod options;

use std::f64::consts::{PI, TAU};

pub use lights::{Body, BodyLight, MoonLight, Sky};
pub use options::Options;

use super::air::{toward, Disc, Dome, Patch};
use super::{Air, Almanac, Moment, Place};
use crate::image_buf::{Rgba, Size};
use file::Format;

/// A bake whose options and path are good.
pub struct SkyBake {
    options: Options,
    place: Place,
    moment: Moment,
    size: Size,
    format: Format,
    path: String,
}

impl SkyBake {
    pub fn new(options: Options, path: &str) -> Result<Self, String> {
        options.check()?;
        let (place, moment) = options.when_and_where()?;
        let size = options.extent()?;
        let (format, path) = Format::of(path)?;
        Ok(Self {
            options,
            place,
            moment,
            size,
            format,
            path,
        })
    }

    /// The one it was given, with an ending.
    pub fn path(&self) -> &str {
        &self.path
    }

    pub fn write(&self) -> Result<Sky, String> {
        let almanac = Almanac::new(&self.place, &self.moment);
        let options = &self.options;
        let air = Air::new(options.altitude, options.haze, options.ground);
        let dome = air.dome(almanac.sun, 1.0);
        let picture = Picture {
            size: self.size,
            dome: &dome,
            disc: options.sun_disc.then(|| air.disc(almanac.sun, 1.0)),
        };
        self.format
            .write(&self.path, self.size, |y, out| picture.row(y, out))?;
        let sun = BodyLight::new(almanac.sun, air.ground_light(almanac.sun, 1.0));
        let moon = &almanac.moon;
        let moon = MoonLight::new(moon, air.ground_light(moon.direction, moon.strength));
        Ok(Sky {
            path: self.path.clone(),
            light: match sun.intensity >= moon.light.intensity {
                true => Body::Sun,
                false => Body::Moon,
            },
            sun,
            moon,
            horizon: lights::horizon(&dome),
        })
    }
}

struct Picture<'a> {
    size: Size,
    dome: &'a Dome,
    disc: Option<Disc<'a>>,
}

impl Picture<'_> {
    fn row(&self, y: u32, out: &mut [Rgba]) {
        let down = [y, y + 1].map(|y| f64::from(y) / f64::from(self.size.height) * PI);
        let disc = self.disc.as_ref().filter(|disc| disc.reaches(down));
        let round = |x: f64| x / f64::from(self.size.width) * TAU - PI;
        for (x, texel) in out.iter_mut().enumerate() {
            let x = x as f64;
            let view = toward((down[0] + down[1]) / 2.0, round(x + 0.5));
            let mut light = self.dome.radiance(view);
            if let Some(disc) = disc {
                let round = [round(x), round(x + 1.0)];
                light += disc.over(&Patch { down, round }).as_vec3();
            }
            *texel = light.extend(1.0).to_array();
        }
    }
}

#[cfg(test)]
#[path = "disc_tests.rs"]
mod disc_tests;
#[cfg(test)]
#[path = "file_tests.rs"]
mod file_tests;
#[cfg(test)]
pub mod tests;
