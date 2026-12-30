use glam::DVec3;

use super::frame::{spherical, Frame};
use super::refraction::Refraction;
use super::{Almanac, Moment, Place};

pub fn at(text: &str) -> Moment {
    Moment::parse(text).unwrap()
}

/// One observer at one moment, to set beside a published row.
pub struct Row {
    pub frame: Frame,
    pub refraction: Refraction,
    pub almanac: Almanac,
}

pub fn row(place: (f64, f64, f64), moment: &str) -> Row {
    let place = Place::new(place.0, place.1, place.2).unwrap();
    let moment = at(moment);
    Row {
        frame: Frame::new(&place, &moment),
        refraction: Refraction::at(place.altitude),
        almanac: Almanac::new(&place, &moment),
    }
}

impl Row {
    /// Where a published right ascension and declination of the date would be seen.
    pub fn seen(&self, ra: [f64; 3], dec: [f64; 3]) -> DVec3 {
        self.refraction
            .lift(self.frame.horizon * equatorial(ra, dec))
    }
}

/// Hours, minutes, seconds and degrees, minutes, seconds; the sign is on every part of `dec`.
pub fn equatorial(ra: [f64; 3], dec: [f64; 3]) -> DVec3 {
    let sum = |of: [f64; 3]| (of[0] + of[1] / 60.0 + of[2] / 3600.0).to_radians();
    spherical(sum(ra) * 15.0, sum(dec))
}

pub fn altitude(direction: DVec3) -> f64 {
    direction.y.asin().to_degrees()
}

/// From north through east.
pub fn azimuth(direction: DVec3) -> f64 {
    direction
        .x
        .atan2(-direction.z)
        .to_degrees()
        .rem_euclid(360.0)
}

pub fn apart(a: DVec3, b: DVec3) -> f64 {
    a.angle_between(b).to_degrees()
}
