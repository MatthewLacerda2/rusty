//! A sky by day or night, under its weather, as a 2:1 panorama, and the light that goes with it.

mod file;
mod lights;
mod options;

use std::f64::consts::{PI, TAU};

pub use lights::{Body, BodyLight, MoonLight, Sky};
pub use options::Options;

use super::air::{toward, Disc, Dome, Patch};
use super::clouds::{self, Asked, Clouds, Noises, Veil};
use super::night::{under_clouds, Night};
use super::weather::Values;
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

    fn asked(&self, weather: &Values) -> Result<Asked, String> {
        Ok(Asked {
            cover: weather.clouds,
            shares: weather.cloud_type.shares()?,
            darkness: weather.cloud_darkness,
            seed: self.options.seed,
            rows: self.size.height,
            ground: self.options.ground,
            city: under_clouds(self.options.light_pollution),
        })
    }

    pub fn write(&self) -> Result<Sky, String> {
        let almanac = Almanac::new(&self.place, &self.moment);
        let options = &self.options;
        let weather = options.settled();
        let air = Air::new(options.altitude, weather.haze, options.ground);
        let dome = air.dome(almanac.sun, 1.0);
        let noises = (weather.clouds > 0.0).then(Noises::new);
        let asked = self.asked(&weather)?;
        let clouds = noises
            .as_ref()
            .map(|noises| Clouds::new(&air, &almanac, &asked, noises));
        let let_down = clouds.as_ref().map_or(1.0, |clouds| clouds.let_down);
        let night = Night::new(&air, &almanac, options, self.size, let_down);
        let gain = options.gain.unwrap_or_else(|| night.gain(&almanac));
        let picture = Picture {
            size: self.size,
            gain: gain as f32,
            night: &night,
            dome: &dome,
            clouds: clouds.as_ref(),
            disc: options.sun_disc.then(|| air.disc(almanac.sun, 1.0)),
        };
        self.format
            .write(&self.path, self.size, |y, out| picture.row(y, out))?;
        let moon = &almanac.moon;
        let given = |toward, strength| air.ground_light(toward, strength).intensity;
        let sunny = given(almanac.sun, 1.0) >= given(moon.direction, moon.strength);
        let straight = |toward| {
            gain * clouds
                .as_ref()
                .map_or(1.0, |clouds| clouds.straight(toward))
        };
        Ok(Sky {
            path: self.path.clone(),
            light: match sunny {
                true => Body::Sun,
                false => Body::Moon,
            },
            sun: BodyLight::new(&air, almanac.sun, 1.0, straight(almanac.sun)),
            moon: MoonLight::new(&air, moon, straight(moon.direction)),
            gain: gain as f32,
            horizon: lights::horizon(&air, |view| {
                let veil = clouds
                    .as_ref()
                    .map_or(Veil::CLEAR, |clouds| clouds.over(view));
                let behind = dome.radiance(view) * veil.left + night.air(view, veil.left);
                (behind + veil.light) * gain as f32
            }),
        })
    }
}

struct Picture<'a> {
    size: Size,
    gain: f32,
    night: &'a Night<'a>,
    dome: &'a Dome,
    clouds: Option<&'a Clouds<'a>>,
    disc: Option<Disc<'a>>,
}

impl Picture<'_> {
    fn row(&self, y: u32, out: &mut [Rgba]) {
        let down = [y, y + 1].map(|y| f64::from(y) / f64::from(self.size.height) * PI);
        let disc = self.disc.as_ref().filter(|disc| disc.reaches(down));
        let round = |x: f64| x / f64::from(self.size.width) * TAU - PI;
        let night = self.night.row(y, down);
        let middle = (down[0] + down[1]) / 2.0;
        let clouds = self
            .clouds
            .map(|clouds| clouds::Row::new(clouds, middle, self.size.width));
        for (x, texel) in out.iter_mut().enumerate() {
            let column = x as u32;
            let x = x as f64;
            let view = toward(middle, round(x + 0.5));
            let patch = Patch {
                down,
                round: [round(x), round(x + 1.0)],
            };
            let veil = clouds
                .as_ref()
                .map_or(Veil::CLEAR, |clouds| clouds.at(column));
            let mut light =
                self.dome.radiance(view) * veil.left + night.at(column, view, &patch, veil.left);
            if let Some(disc) = disc {
                light += disc.over(&patch).as_vec3() * veil.left;
            }
            *texel = ((light + veil.light) * self.gain).extend(1.0).to_array();
        }
    }
}

#[cfg(test)]
mod cloud_tests;
#[cfg(test)]
#[path = "disc_tests.rs"]
mod disc_tests;
#[cfg(test)]
#[path = "file_tests.rs"]
mod file_tests;
#[cfg(test)]
mod milky_way_tests;
#[cfg(test)]
mod night_tests;
#[cfg(test)]
mod options_tests;
#[cfg(test)]
pub mod tests;
#[cfg(test)]
mod time_of_day_tests;
#[cfg(test)]
mod weather_tests;
