//! Low-precision positions after Meeus, *Astronomical Algorithms* (2nd ed.; chapters in the
//! code): the sun within 0.05°, the moon and the planets within 0.5°.

mod frame;
mod moment;
mod moon;
mod planets;
mod refraction;
mod sun;

use glam::{DMat3, DVec3};

pub use moment::Moment;
pub use moon::{of_magnitude, Moon};
pub use planets::{Planet, Planets};

use frame::Frame;
use refraction::Refraction;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    latitude: f64,
    longitude: f64,
    altitude: f64,
}

impl Place {
    /// Degrees, north and east positive, and metres above the sea.
    pub fn new(latitude: f64, longitude: f64, altitude: f64) -> Result<Self, String> {
        let within = |name: &str, value: f64, low: f64, high: f64| {
            if (low..=high).contains(&value) {
                Ok(value)
            } else {
                Err(format!("{name} {value} is not between {low} and {high}"))
            }
        };
        Ok(Self {
            latitude: within("latitude", latitude, -90.0, 90.0)?,
            longitude: within("longitude", longitude, -180.0, 180.0)?,
            altitude: within("altitude", altitude, -500.0, 20_000.0)?,
        })
    }
}

/// Every direction is a unit vector toward the body as the eye sees it, refraction included; one
/// below the horizon has a negative `y`.
#[derive(Clone, Debug, PartialEq)]
pub struct Almanac {
    pub sun: DVec3,
    pub moon: Moon,
    pub planets: Planets,
    /// Turns a J2000 catalogue direction, before refraction, into the engine's. Its transpose
    /// turns one back.
    pub stars: DMat3,
    refraction: Refraction,
}

impl Almanac {
    pub fn new(place: &Place, moment: &Moment) -> Self {
        let frame = Frame::new(place, moment);
        let refraction = Refraction::at(place.altitude);
        let sun = sun::geocentric(&frame);
        Self {
            sun: refraction.lift((frame.horizon * sun).normalize()),
            moon: moon::seen(&frame, &refraction, sun),
            planets: planets::seen(&frame, &refraction),
            stars: frame.stars,
            refraction,
        }
    }

    /// Where a catalogue star is seen, from its J2000 right ascension and declination in degrees.
    pub fn star(&self, right_ascension: f64, declination: f64) -> DVec3 {
        let (sin_ra, cos_ra) = right_ascension.to_radians().sin_cos();
        let (sin_dec, cos_dec) = declination.to_radians().sin_cos();
        self.refraction
            .lift(self.stars * DVec3::new(cos_dec * cos_ra, cos_dec * sin_ra, sin_dec))
    }
}

#[cfg(test)]
mod compass_tests;
#[cfg(test)]
mod moon_tests;
#[cfg(test)]
mod planets_tests;
#[cfg(test)]
mod published;
#[cfg(test)]
mod stars_tests;
#[cfg(test)]
mod sun_tests;
