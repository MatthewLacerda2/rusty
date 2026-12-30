//! A clear sky, by day or night, as a 2:1 panorama, and the light that goes with it.

mod file;
mod lights;
mod options;

use std::f64::consts::{PI, TAU};

pub use lights::{Body, BodyLight, MoonLight, Sky};
pub use options::Options;

use super::air::{toward, Disc, Dome, Patch};
use super::night::{self, Night};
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
        let gain = options
            .gain
            .unwrap_or_else(|| night::gain(night::sunk(&air, almanac.sun)));
        let night = Night::new(&air, &almanac, options, self.size);
        let picture = Picture {
            size: self.size,
            gain: gain as f32,
            night: &night,
            dome: &dome,
            disc: options.sun_disc.then(|| air.disc(almanac.sun, 1.0)),
        };
        self.format
            .write(&self.path, self.size, |y, out| picture.row(y, out))?;
        let sun = BodyLight::new(&air, almanac.sun, 1.0, gain);
        let moon = MoonLight::new(&air, &almanac.moon, gain);
        Ok(Sky {
            path: self.path.clone(),
            light: match sun.intensity >= moon.light.intensity {
                true => Body::Sun,
                false => Body::Moon,
            },
            sun,
            moon,
            gain: gain as f32,
            horizon: lights::horizon(&air, |view| {
                (dome.radiance(view) + night.air(view)) * gain as f32
            }),
        })
    }
}

struct Picture<'a> {
    size: Size,
    gain: f32,
    night: &'a Night<'a>,
    dome: &'a Dome,
    disc: Option<Disc<'a>>,
}

impl Picture<'_> {
    fn row(&self, y: u32, out: &mut [Rgba]) {
        let down = [y, y + 1].map(|y| f64::from(y) / f64::from(self.size.height) * PI);
        let disc = self.disc.as_ref().filter(|disc| disc.reaches(down));
        let round = |x: f64| x / f64::from(self.size.width) * TAU - PI;
        let night = self.night.row(y, down);
        for (x, texel) in out.iter_mut().enumerate() {
            let column = x as u32;
            let x = x as f64;
            let view = toward((down[0] + down[1]) / 2.0, round(x + 0.5));
            let patch = Patch {
                down,
                round: [round(x), round(x + 1.0)],
            };
            let mut light = self.dome.radiance(view) + night.at(column, view, &patch);
            if let Some(disc) = disc {
                light += disc.over(&patch).as_vec3();
            }
            *texel = (light * self.gain).extend(1.0).to_array();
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
mod night_tests;
#[cfg(test)]
mod options_tests;
#[cfg(test)]
pub mod tests;
