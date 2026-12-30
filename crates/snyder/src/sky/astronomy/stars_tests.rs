use glam::DVec3;

use super::published::{altitude, apart, azimuth, equatorial, row};

const SYDNEY: (f64, f64, f64) = (-33.87, 151.21, 0.0);
const LONDON: (f64, f64, f64) = (51.51, -0.13, 0.0);

// The Hipparcos Catalogue at J2000: right ascension and declination in degrees.
const POLARIS: (f64, f64) = (37.9545, 89.2641);
const ACRUX: (f64, f64) = (186.6496, -63.0991);
const GACRUX: (f64, f64) = (187.7915, -57.1132);
const RIGEL: (f64, f64) = (78.6345, -8.2016);
const DENEB: (f64, f64) = (310.3580, 45.2803);

fn through_a_day(place: (f64, f64, f64), star: (f64, f64)) -> Vec<DVec3> {
    let quarter = |i: u32| format!("2026-05-10T{:02}:{:02}Z", i / 4, i % 4 * 15);
    let at = |i| row(place, &quarter(i)).almanac.star(star.0, star.1);
    (0..96).map(at).collect()
}

fn low_and_high(seen: &[DVec3]) -> (f64, f64) {
    seen.iter().fold((90.0, -90.0), |(low, high), s| {
        (altitude(*s).min(low), altitude(*s).max(high))
    })
}

#[test]
fn polaris_stands_north_as_high_as_london_is() {
    for seen in through_a_day(LONDON, POLARIS) {
        assert!((altitude(seen) - LONDON.0).abs() < 0.75);
        assert!(seen.z < 0.0 && seen.x.abs() < 0.013, "{seen}");
    }
    let (_, high) = low_and_high(&through_a_day(SYDNEY, POLARIS));
    assert!(high < -33.0, "{high} from Sydney");
}

/// A star's height at its transits is its declination and the latitude, added.
#[test]
fn the_southern_cross_circles_sydney_and_never_rises_in_london() {
    let acrux = through_a_day(SYDNEY, ACRUX);
    let (low, high) = low_and_high(&acrux);
    assert!(
        (low - 7.1).abs() < 0.4 && (high - 60.6).abs() < 0.2,
        "{low} {high}"
    );
    let gacrux = through_a_day(SYDNEY, GACRUX);
    let top = acrux
        .iter()
        .zip(&gacrux)
        .max_by(|a, b| a.0.y.total_cmp(&b.0.y));
    let (foot, head) = top.unwrap();
    assert!(foot.z > 0.4, "it stands in the south: {foot}");
    assert!(
        (altitude(*head) - altitude(*foot) - 6.0).abs() < 0.2,
        "upright"
    );
    assert!(low_and_high(&through_a_day(LONDON, ACRUX)).1 < 0.0);
}

/// USNO: Rigel from Philadelphia, 29 April 2006; Deneb's apparent place of 25 March 2006.
#[test]
fn a_catalogue_star_stands_where_the_usno_puts_it() {
    let philadelphia = (40.0, -75.15, 0.0);
    for (clock, height, bearing) in [
        ("10:11", 0.0, 100.0),
        ("15:45", 42.0, 180.0),
        ("21:19", 0.0, 260.0),
    ] {
        let row = row(philadelphia, &format!("2006-04-29T{clock}-04:00"));
        let rigel = row.almanac.star(RIGEL.0, RIGEL.1);
        assert!((altitude(rigel) - height).abs() < 0.6, "{rigel}");
        assert!((azimuth(rigel) - bearing).abs() < 0.8, "{rigel}");
    }
    let row = row(philadelphia, "2006-03-25T00:00Z");
    let of_date = row.frame.horizon.transpose() * row.frame.stars * degrees(DENEB);
    let off = apart(
        of_date,
        equatorial([20.0, 41.0, 37.121], [45.0, 17.0, 46.02]),
    );
    assert!(off < 0.01, "{off}");
}

fn degrees(star: (f64, f64)) -> DVec3 {
    super::frame::spherical(star.0.to_radians(), star.1.to_radians())
}
