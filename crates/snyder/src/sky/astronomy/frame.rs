use glam::{DMat3, DVec3};

use super::{Moment, Place};

pub(super) const EARTH_RADIUS_KM: f64 = 6378.137;

/// The turns between the skies the formulas speak of and the engine's axes, for one place and
/// moment. "Equatorial" has X at the equinox and Z at the north pole; "ecliptic" shares its X.
pub(super) struct Frame {
    pub centuries: f64,
    /// Radians added to an ecliptic longitude by nutation.
    pub nutation: f64,
    /// Ecliptic to equatorial, both of the date.
    pub ecliptic: DMat3,
    /// Equatorial of the date to the engine's.
    pub horizon: DMat3,
    /// Equatorial of J2000 to the engine's.
    pub stars: DMat3,
    pub observer_km: f64,
}

impl Frame {
    pub fn new(place: &Place, moment: &Moment) -> Self {
        let t = moment.centuries();
        let (nutation, wobble) = nutation(t);
        let mean = arcsec(84_381.448 - 46.8150 * t - 0.000_59 * t * t + 0.001_813 * t * t * t);
        let obliquity = mean + wobble;
        let ecliptic = DMat3::from_rotation_x(obliquity);
        let sidereal = greenwich_sidereal(moment.days_ut())
            + nutation * obliquity.cos()
            + place.longitude.to_radians();
        let horizon = horizon(sidereal, place.latitude.to_radians());
        let nutate = ecliptic * DMat3::from_rotation_z(nutation) * DMat3::from_rotation_x(-mean);
        Self {
            centuries: t,
            nutation,
            ecliptic,
            horizon,
            stars: horizon * nutate * precession(t),
            observer_km: EARTH_RADIUS_KM + place.altitude / 1000.0,
        }
    }
}

pub(super) fn arcsec(value: f64) -> f64 {
    (value / 3600.0).to_radians()
}

pub(super) fn spherical(longitude: f64, latitude: f64) -> DVec3 {
    let (sin_lon, cos_lon) = longitude.sin_cos();
    let (sin_lat, cos_lat) = latitude.sin_cos();
    DVec3::new(cos_lat * cos_lon, cos_lat * sin_lon, sin_lat)
}

/// Rows are the engine's axes seen from the equator: east, the zenith and south.
fn horizon(sidereal: f64, latitude: f64) -> DMat3 {
    let east = DVec3::new(-sidereal.sin(), sidereal.cos(), 0.0);
    let up = spherical(sidereal, latitude);
    DMat3::from_cols(east, up, east.cross(up)).transpose()
}

/// Meeus 12.4, in radians.
fn greenwich_sidereal(days: f64) -> f64 {
    let t = days / 36_525.0;
    let degrees = 280.460_618_37 + 360.985_647_366_29 * days + 0.000_387_933 * t * t;
    degrees.rem_euclid(360.0).to_radians()
}

/// Meeus 22: in longitude and in obliquity, in radians.
fn nutation(t: f64) -> (f64, f64) {
    let node = (125.044_52 - 1_934.136_261 * t).to_radians();
    let sun = 2.0 * (280.4665 + 36_000.769_8 * t).to_radians();
    let moon = 2.0 * (218.3165 + 481_267.881_3 * t).to_radians();
    let longitude =
        -17.20 * node.sin() - 1.32 * sun.sin() - 0.23 * moon.sin() + 0.21 * (2.0 * node).sin();
    let obliquity =
        9.20 * node.cos() + 0.57 * sun.cos() + 0.10 * moon.cos() - 0.09 * (2.0 * node).cos();
    (arcsec(longitude), arcsec(obliquity))
}

/// Meeus 21.3: J2000's equator and equinox to the date's.
fn precession(t: f64) -> DMat3 {
    let zeta = arcsec((2306.2181 + (0.301_88 + 0.017_998 * t) * t) * t);
    let z = arcsec((2306.2181 + (1.094_68 + 0.018_203 * t) * t) * t);
    let theta = arcsec((2004.3109 - (0.426_65 + 0.041_833 * t) * t) * t);
    DMat3::from_rotation_z(z) * DMat3::from_rotation_y(-theta) * DMat3::from_rotation_z(zeta)
}
