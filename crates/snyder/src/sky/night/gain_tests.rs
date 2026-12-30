use glam::{DVec3, Vec3};

use super::gain::{gain, light, opened_to, sunk, MOONLIT};
use super::glow::Glow;
use crate::sky::{Air, Almanac, Moment, Place};

const GROUND: Vec3 = Vec3::splat(0.3);

fn at(height: f64) -> DVec3 {
    let (up, level) = height.to_radians().sin_cos();
    DVec3::new(level, up, 0.0)
}

/// 1 May 2026 at midnight, full; its sun and moon then moved.
fn almanac(sun: f64, moon: f64, strength: f64) -> Almanac {
    let place = Place::new(0.0, 0.0, 0.0).unwrap();
    let mut almanac = Almanac::new(&place, &Moment::parse("2026-05-02T00:00Z").unwrap());
    almanac.sun = at(sun);
    almanac.moon.direction = at(moon);
    almanac.moon.strength *= strength;
    almanac
}

#[test]
fn nothing_is_gained_while_any_of_the_sun_shows() {
    for (altitude, set) in [(0.0, -0.28), (10_000.0, -3.47)] {
        let air = Air::new(altitude, 1.0, GROUND);
        let [up, showing, gone] = [30.0, set + 0.04, set - 1.0].map(|h| sunk(&air, at(h)));
        assert_eq!((up, showing), (0.0, 0.0), "at {altitude} m");
        assert!((0.9..1.1).contains(&gone), "{gone} at {altitude} m");
        let glow = Glow::new(air.dip(), 1.0, GROUND);
        assert_eq!(gain(&air, &almanac(set + 0.04, 60.0, 1.0), &glow), 1.0);
    }
}

/// As the sky darkens a million times over.
#[test]
fn a_moonless_dusk_is_seen_as_dim_as_the_sunset_left_it() {
    let air = Air::new(0.0, 1.0, GROUND);
    let glow = Glow::new(0.0, 0.0, GROUND);
    let seen = |step: i32| {
        let almanac = almanac(-0.5 - 0.25 * f64::from(step), -60.0, 0.0);
        gain(&air, &almanac, &glow) * light(&air, &almanac, &glow)
    };
    let sunset = seen(0);
    for step in 1..=80 {
        let now = seen(step) / sunset;
        assert!((0.4..2.0).contains(&now), "{step}: {now}");
    }
}

#[test]
fn a_thinner_or_a_lower_moon_and_a_darker_place_open_it_further() {
    let air = Air::new(0.0, 1.0, GROUND);
    let night = |height, strength, city| {
        let glow = Glow::new(0.0, city, GROUND);
        gain(&air, &almanac(-60.0, height, strength), &glow)
    };
    let full = night(80.0, 1.0, 0.0);
    assert!((full / MOONLIT - 1.0).abs() < 0.1, "{full}");
    let (low, thin) = (night(5.0, 1.0, 0.0), night(80.0, 0.01, 0.0));
    let none = night(-60.0, 1.0, 0.0);
    assert!(low > 2.0 * full && thin > 5.0 * full, "{low} {thin}");
    assert!(none > 50.0 * full && none > 1.5 * thin, "{none}");
    let city = night(-60.0, 1.0, 1.0);
    assert!(city < 2.0 * full, "{city} beside {full}");
}

#[test]
fn less_light_never_looks_like_more() {
    let looks = |step: i32| {
        let light = 1e-9 * 1.1_f64.powi(step);
        light * opened_to(light)
    };
    assert!((0..200).all(|step| looks(step + 1) > looks(step)));
}

/// Moonrise, moonset, dusk and dawn of a whole day, under a full, a half and a new moon.
#[test]
fn no_minute_of_a_day_jumps() {
    let air = Air::new(0.0, 1.0, GROUND);
    let glow = Glow::new(0.0, 0.0, GROUND);
    for (latitude, day) in [
        (0.0, "2026-05-01"),
        (45.0, "2026-05-09"),
        (-70.0, "2026-05-16"),
    ] {
        let place = Place::new(latitude, 0.0, 0.0).unwrap();
        let at = |minute: u32| {
            let time = format!("{day}T{:02}:{:02}Z", minute / 60, minute % 60);
            let almanac = Almanac::new(&place, &Moment::parse(&time).unwrap());
            let gain = gain(&air, &almanac, &glow);
            [gain, gain * light(&air, &almanac, &glow)].map(f64::ln)
        };
        let day_long: Vec<_> = (0..24 * 60).map(at).collect();
        for (minute, two) in day_long.windows(2).enumerate() {
            let [gain, seen] = [0, 1].map(|i| (two[1][i] - two[0][i]).abs());
            assert!(
                gain < 0.4 && seen < 0.2,
                "{gain} {seen} at minute {minute}, {day}"
            );
        }
    }
}
