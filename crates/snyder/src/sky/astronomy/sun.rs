use glam::DVec3;

use super::frame::{spherical, Frame};

const AU_KM: f64 = 149_597_870.7;

/// Meeus 25, the low-precision sun: its place in the equatorial frame of the date, in km from
/// the Earth's centre, aberration included.
pub(super) fn geocentric(frame: &Frame) -> DVec3 {
    let t = frame.centuries;
    let mean_longitude = 280.466_46 + 36_000.769_83 * t + 0.000_303_2 * t * t;
    let anomaly = (357.529_11 + 35_999.050_29 * t - 0.000_153_7 * t * t).to_radians();
    let eccentricity = 0.016_708_634 - 0.000_042_037 * t;
    let centre = (1.914_602 - 0.004_817 * t) * anomaly.sin()
        + (0.019_993 - 0.000_101 * t) * (2.0 * anomaly).sin()
        + 0.000_289 * (3.0 * anomaly).sin();
    let true_anomaly = anomaly + centre.to_radians();
    let distance = 1.000_001_018 * (1.0 - eccentricity * eccentricity)
        / (1.0 + eccentricity * true_anomaly.cos());
    let longitude = (mean_longitude + centre - 0.005_69).to_radians() + frame.nutation;
    frame.ecliptic * spherical(longitude, 0.0) * distance * AU_KM
}
