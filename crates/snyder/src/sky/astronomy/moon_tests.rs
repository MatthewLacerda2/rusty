use super::published::{altitude, apart, azimuth, equatorial, row};
use super::{moon, Moon};

const ATLANTA: (f64, f64, f64) = (33.76, -84.41, 322.0);
const FAIRBANKS: (f64, f64, f64) = (64.81, -147.75, 0.0);
const SYDNEY: (f64, f64, f64) = (-33.87, 151.21, 0.0);

fn seen(place: (f64, f64, f64), moment: &str) -> Moon {
    row(place, moment).almanac.moon
}

/// USNO, *Apparent Geocentric Positions* and, for Atlanta, *Apparent Topocentric Positions*.
#[test]
fn the_moon_stands_where_the_usno_puts_it() {
    for (day, ra, dec, km) in [
        (
            "2008-07-25",
            [1.0, 15.0, 30.229],
            [13.0, 5.0, 3.13],
            375_597.661,
        ),
        (
            "2008-07-30",
            [6.0, 18.0, 42.006],
            [27.0, 3.0, 44.85],
            363_883.612,
        ),
        (
            "2008-08-05",
            [11.0, 49.0, 39.218],
            [-2.0, -35.0, -37.0],
            385_328.843,
        ),
    ] {
        let there = moon::geocentric(&row(ATLANTA, &format!("{day}T00:00Z")).frame);
        assert!(apart(there, equatorial(ra, dec)) < 0.03, "{day}");
        assert!((there.length() - km).abs() < 100.0, "{}", there.length());
    }
    for (day, ra, dec) in [
        ("2008-07-01", [4.0, 27.0, 8.925], [25.0, 59.0, 7.67]),
        ("2008-07-05", [8.0, 45.0, 28.364], [18.0, 16.0, 31.44]),
        ("2008-07-10", [12.0, 51.0, 19.665], [-10.0, -57.0, -10.73]),
    ] {
        let row = row(ATLANTA, &format!("{day}T00:00Z"));
        let off = apart(row.almanac.moon.direction, row.seen(ra, dec));
        assert!(off < 0.03, "{off} on {day}");
    }
}

/// USNO, *Rise and Set for the Moon*: Boston 1984, and Fairbanks 2006 with azimuths. For Sydney,
/// sunrisesunset.com's calendar of October 2024.
#[test]
fn the_moon_rises_and_sets_where_and_when_the_tables_say() {
    for (place, moment, bearing) in [
        ((42.32, -71.08, 0.0), "1984-01-01T05:53-05:00", None),
        ((42.32, -71.08, 0.0), "1984-01-01T15:01-05:00", None),
        (FAIRBANKS, "2006-06-19T01:58-08:00", Some(80.0)),
        (FAIRBANKS, "2006-06-19T16:08-08:00", Some(289.0)),
        (FAIRBANKS, "2006-07-03T14:58-08:00", Some(107.0)),
        (SYDNEY, "2024-10-10T01:18+11:00", None),
        (SYDNEY, "2024-10-10T10:49+11:00", None),
        (SYDNEY, "2024-10-17T18:58+11:00", None),
    ] {
        let moon = seen(place, moment).direction;
        let edge = altitude(moon) + 0.26;
        assert!(edge.abs() < 0.3, "{edge} at {moment}");
        if let Some(bearing) = bearing {
            assert!((azimuth(moon) - bearing).abs() < 1.0, "{moment}");
        }
    }
}

/// The same Fairbanks table: no setting on 24 June, and the lowest 2° in the north.
#[test]
fn a_high_moon_never_sets_inside_the_far_north() {
    let low = seen(FAIRBANKS, "2006-06-24T00:42-08:00").direction;
    assert!((altitude(low) - 2.0).abs() < 0.8, "{}", altitude(low));
    assert!(low.z < -0.99, "{low}");
}

/// USNO, *1980 Phases of the Moon* and *Fraction of the Moon Illuminated*, 2018.
#[test]
fn the_phases_fall_on_the_usnos_minutes() {
    for (moment, lit, slack) in [
        ("1980-01-17T21:19Z", 0.0, 0.003),
        ("1980-02-01T02:21Z", 1.0, 0.003),
        ("1980-08-10T19:09Z", 0.0, 0.003),
        ("1980-07-27T18:54Z", 1.0, 0.003),
        ("1980-01-24T13:58Z", 0.5, 0.015),
        ("2018-09-12T05:00Z", 0.08, 0.015),
        ("2018-09-15T05:00Z", 0.33, 0.015),
        ("2018-09-18T05:00Z", 0.62, 0.015),
    ] {
        let moon = seen(ATLANTA, moment);
        assert!((moon.illuminated - lit).abs() < slack, "{moon:?} {moment}");
    }
}

/// Meeus, example 48.a: 1992 April 12, 0h, the bright limb at 285.0° from north through east
/// and 0.68 lit. The place is the one it stands over.
#[test]
fn the_lit_side_tilts_as_meeus_example_does() {
    let row = row((13.77, -65.6, 0.0), "1992-04-12T00:00Z");
    let moon = row.almanac.moon;
    assert!(altitude(moon.direction) > 88.0);
    let [toward, lit] = [moon.direction, moon.lit_side].map(|v| row.frame.horizon.transpose() * v);
    let east = glam::DVec3::Z.cross(toward).normalize();
    let limb = lit
        .dot(east)
        .atan2(lit.dot(toward.cross(east)))
        .to_degrees();
    assert!((limb.rem_euclid(360.0) - 285.0).abs() < 0.5, "{limb}");
    assert!((moon.illuminated - 0.68).abs() < 0.005);
}

/// JPL Horizons' apparent magnitudes for January 2025; the sun's is -26.74.
#[test]
fn the_moons_light_is_its_magnitude() {
    for (moment, magnitude) in [("2025-01-07", -10.242), ("2025-01-14", -12.646)] {
        let strength = seen(ATLANTA, &format!("{moment}T00:00Z")).strength;
        let ours = -26.74 - 2.5 * strength.log10();
        assert!((ours - magnitude).abs() < 0.25, "{ours} on {moment}");
    }
}
