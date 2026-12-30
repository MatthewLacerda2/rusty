use super::published::{apart, row};

const GREENWICH: (f64, f64, f64) = (51.48, 0.0, 0.0);

/// Apparent places of the date: Venus from Meeus' example 33.a, Mars and Saturn from JPL
/// Horizons (DE405 and its successors), Jupiter from the USNO and from Horizons.
#[test]
fn the_planets_stand_where_the_ephemerides_put_them() {
    let planets = |moment| row(GREENWICH, moment).almanac.planets;
    for (moment, seen, ra, dec) in [
        (
            "1992-12-20T00:00Z",
            planets("1992-12-20T00:00Z").venus,
            [21.0, 4.0, 41.5],
            [-18.0, -53.0, -16.8],
        ),
        (
            "2003-12-16T00:00Z",
            planets("2003-12-16T00:00Z").mars,
            [23.0, 59.0, 24.03],
            [0.0, -27.0, -54.2],
        ),
        (
            "2008-05-06T00:00Z",
            planets("2008-05-06T00:00Z").jupiter,
            [19.0, 36.0, 34.6],
            [-21.0, -37.0, -28.2],
        ),
        (
            "2008-07-25T00:00Z",
            planets("2008-07-25T00:00Z").jupiter,
            [19.0, 7.0, 26.047],
            [-22.0, -45.0, -58.37],
        ),
        (
            "2014-12-10T00:00Z",
            planets("2014-12-10T00:00Z").saturn,
            [15.0, 46.0, 43.15],
            [-17.0, -57.0, -4.6],
        ),
    ] {
        let off = apart(seen.direction, row(GREENWICH, moment).seen(ra, dec));
        assert!(off < 0.15, "{off} at {moment}");
    }
}

/// Mars and Jupiter at close oppositions and Mars far away, Venus near its best, and Saturn with
/// its rings edge-on.
#[test]
fn the_planets_are_as_bright_as_they_were_seen() {
    let planets = |day: &str| row(GREENWICH, &format!("{day}T00:00Z")).almanac.planets;
    for (name, seen, magnitude) in [
        ("Mars", planets("2003-08-28").mars, -2.9),
        ("far Mars", planets("2019-08-01").mars, 1.8),
        ("Jupiter", planets("2022-09-26").jupiter, -2.9),
        ("Venus", planets("2020-04-28").venus, -4.5),
        ("Saturn", planets("2009-03-08").saturn, 0.5),
    ] {
        let off = (seen.magnitude - magnitude).abs();
        assert!(off < 0.35, "{name}: {} for {magnitude}", seen.magnitude);
    }
}
