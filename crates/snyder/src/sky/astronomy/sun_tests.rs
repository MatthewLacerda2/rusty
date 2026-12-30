use super::published::{altitude, apart, azimuth, equatorial, row};
use super::sun;

const ATLANTA: (f64, f64, f64) = (33.76, -84.41, 322.0);
const TROMSO: (f64, f64, f64) = (69.65, 18.96, 0.0);

/// USNO, *Apparent Geocentric Positions*.
#[test]
fn the_sun_stands_where_the_usno_puts_it() {
    for (day, ra, dec) in [
        ("2007-09-25", [12.0, 5.0, 42.537], [0.0, -37.0, -7.31]),
        ("2007-09-30", [12.0, 23.0, 42.925], [-2.0, -33.0, -50.92]),
        ("2007-10-06", [12.0, 45.0, 28.5], [-4.0, -53.0, -6.07]),
    ] {
        let row = row(ATLANTA, &format!("{day}T00:00Z"));
        let off = apart(sun::geocentric(&row.frame), equatorial(ra, dec));
        assert!(off < 0.01, "{off} on {day}");
    }
}

/// NREL, *Solar Position Algorithm* (TP-560-34302), table A5.1: Golden, Colorado.
#[test]
fn the_sun_stands_where_nrel_puts_it() {
    let golden = (39.742_476, -105.1786, 1830.14);
    let sun = row(golden, "2003-10-17T12:30:30-07:00").almanac.sun;
    assert!((altitude(sun) - 39.888_378).abs() < 0.01);
    assert!((azimuth(sun) - 194.340_241).abs() < 0.01);
}

/// USNO, *Rise and Set for the Sun for 2007*, Atlanta; and for Sydney the Judicial Commission
/// of New South Wales' *Perpetual Calendar*, 22 June, which names no year, and
/// sunrisesunset.com's of October 2024. Times are to the minute, a fifth of a degree here.
#[test]
fn the_sun_rises_and_sets_on_the_almanacs_minute() {
    let sydney = (-33.87, 151.21, 0.0);
    for (place, moment) in [
        (ATLANTA, "2007-01-01T07:43-05:00"),
        (ATLANTA, "2007-01-01T17:40-05:00"),
        (ATLANTA, "2007-06-01T05:28-05:00"),
        (ATLANTA, "2007-06-01T19:43-05:00"),
        (ATLANTA, "2007-10-01T06:32-05:00"),
        (ATLANTA, "2007-10-01T18:22-05:00"),
        (sydney, "2026-06-22T07:00+10:00"),
        (sydney, "2026-06-22T16:54+10:00"),
        (sydney, "2024-10-10T06:20+11:00"),
        (sydney, "2024-10-10T19:04+11:00"),
    ] {
        let sun = row(place, moment).almanac.sun;
        // The disc's upper edge is on the horizon, 16' over its middle.
        let edge = altitude(sun) + 16.0 / 60.0;
        assert!(edge.abs() < 0.2, "{edge} at {moment}");
        assert_eq!(sun.x > 0.0, azimuth(sun) < 180.0);
    }
}

/// Visit Tromsø: the midnight sun lasts from around 20 May to 22 July. The same circle keeps
/// it down from late November to mid January.
#[test]
fn inside_the_polar_circle_a_june_sun_never_sets() {
    let heights = |day: &str| {
        let minutes = (0..24 * 6).map(|i| format!("{:02}:{}0", i / 6, i % 6));
        let sun = |clock: String| row(TROMSO, &format!("{day}T{clock}+02:00")).almanac.sun;
        let all: Vec<f64> = minutes.map(|m| altitude(sun(m)) + 16.0 / 60.0).collect();
        let low = all.iter().copied().fold(f64::MAX, f64::min);
        (low, all.iter().copied().fold(f64::MIN, f64::max))
    };
    for day in ["2024-05-22", "2024-06-21", "2024-07-20"] {
        assert!(heights(day).0 > 0.0, "it sets on {day}");
    }
    for day in ["2024-05-10", "2024-08-01"] {
        assert!(heights(day).0 < 0.0, "it never sets on {day}");
    }
    assert!(heights("2024-12-21").1 < 0.0, "it rises in December");
}
