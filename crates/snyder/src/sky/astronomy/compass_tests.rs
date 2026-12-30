use glam::DVec3;

use super::published::{altitude, azimuth, row};
use super::Place;

const PHILADELPHIA: (f64, f64, f64) = (40.0, -75.15, 0.0);

/// The engine's camera takes its right as `forward × up`.
#[test]
fn facing_north_the_noon_sun_is_behind_and_it_rises_on_the_right() {
    let north = DVec3::NEG_Z;
    let right = north.cross(DVec3::Y);
    assert_eq!(right, DVec3::X, "east is on the right");
    let sun = |clock: &str| {
        row(PHILADELPHIA, &format!("2026-03-20T{clock}-05:00"))
            .almanac
            .sun
    };
    let (rise, noon, set) = (sun("06:10"), sun("12:08"), sun("18:15"));
    assert!(rise.dot(right) > 0.99, "{rise}");
    assert!(noon.dot(north) < -0.6 && noon.y > 0.7, "{noon}");
    assert!(noon.dot(right).abs() < 0.02, "{noon}");
    assert!(set.dot(right) < -0.99, "{set}");
}

#[test]
fn a_southern_noon_sun_stands_in_the_north() {
    let sun = row((-33.87, 151.21, 0.0), "2026-06-21T11:57+10:00")
        .almanac
        .sun;
    assert!((altitude(sun) - 32.7).abs() < 0.1, "90° - 33.87° - 23.44°");
    let azimuth = (azimuth(sun) + 180.0).rem_euclid(360.0) - 180.0;
    assert!(azimuth.abs() < 0.5, "{azimuth}");
}

#[test]
fn a_place_off_the_map_is_refused_by_name() {
    for (place, name) in [
        ((90.1, 0.0, 0.0), "latitude"),
        ((f64::NAN, 0.0, 0.0), "latitude"),
        ((0.0, 181.0, 0.0), "longitude"),
        ((0.0, 0.0, f64::INFINITY), "altitude"),
    ] {
        let why = Place::new(place.0, place.1, place.2).unwrap_err();
        assert!(why.starts_with(name), "{why}");
    }
}

#[test]
fn the_poles_have_a_sky_too() {
    for latitude in [90.0, -90.0] {
        let almanac = row((latitude, 0.0, 0.0), "2026-06-21T12:00Z").almanac;
        assert!(almanac.stars.is_finite() && almanac.sun.is_normalized());
        assert!((altitude(almanac.sun).abs() - 23.44).abs() < 0.05);
        assert!(almanac.moon.lit_side.dot(almanac.moon.direction).abs() < 1e-9);
    }
}
