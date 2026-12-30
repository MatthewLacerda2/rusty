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
        let glow = Glow::new(air.dip(), 1.0, GROUND, 1.0);
        assert_eq!(gain(&air, &almanac(set + 0.04, 60.0, 1.0), &glow, 1.0), 1.0);
    }
}

/// As the sky darkens a million times over. Darkest while the last band dazzles.
#[test]
fn the_ground_is_never_lost_in_a_moonless_dusk_nor_brighter_than_at_sunset() {
    let air = Air::new(0.0, 1.0, GROUND);
    let glow = Glow::new(0.0, 0.0, GROUND, 1.0);
    let seen = |step: i32| {
        let almanac = almanac(-0.5 - 0.25 * f64::from(step), -60.0, 0.0);
        gain(&air, &almanac, &glow, 1.0) * light(&air, &almanac, &glow, 1.0)
    };
    let sunset = seen(0);
    for step in 1..=80 {
        let now = seen(step) / sunset;
        assert!((0.03..1.0).contains(&now), "{step}: {now}");
    }
}

#[test]
fn a_dusk_band_is_never_drawn_brighter_than_the_sunsets() {
    for (altitude, haze) in [(0.0, 1.0), (0.0, 5.0), (10_000.0, 1.0)] {
        let air = Air::new(altitude, haze, GROUND);
        let glow = Glow::new(air.dip(), 0.0, GROUND, 1.0);
        let band = |under: i32| {
            let sun = -air.dip().to_degrees() - f64::from(under);
            let almanac = almanac(sun, -60.0, 0.0);
            let dome = air.dome(almanac.sun, 1.0);
            let seen = (0..12).map(|step| {
                let up = (0.05 + 0.25 * f64::from(step)).to_radians() - air.dip();
                dome.radiance(at(up.to_degrees())).max_element()
            });
            f64::from(seen.fold(0.0, f32::max)) * gain(&air, &almanac, &glow, 1.0)
        };
        let sunset = band(0);
        for under in (4..=16).step_by(2) {
            let now = band(under) / sunset;
            assert!(
                now < 1.0,
                "{under} under at {altitude} m, haze {haze}: {now}"
            );
        }
    }
}

#[test]
fn a_thinner_or_a_lower_moon_and_a_darker_place_open_it_further() {
    let air = Air::new(0.0, 1.0, GROUND);
    let night = |height, strength, city| {
        let glow = Glow::new(0.0, city, GROUND, 1.0);
        gain(&air, &almanac(-60.0, height, strength), &glow, 1.0)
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
    let glow = Glow::new(0.0, 0.0, GROUND, 1.0);
    // A dusk's band fades by a fifth in a minute, and a moonlit ground is seen that much better.
    for (latitude, day) in [
        (0.0, "2026-05-01"),
        (45.0, "2026-05-09"),
        (-70.0, "2026-05-16"),
    ] {
        let place = Place::new(latitude, 0.0, 0.0).unwrap();
        let at = |minute: u32| {
            let time = format!("{day}T{:02}:{:02}Z", minute / 60, minute % 60);
            let almanac = Almanac::new(&place, &Moment::parse(&time).unwrap());
            let gain = gain(&air, &almanac, &glow, 1.0);
            [gain, gain * light(&air, &almanac, &glow, 1.0)].map(f64::ln)
        };
        let day_long: Vec<_> = (0..24 * 60).map(at).collect();
        for (minute, two) in day_long.windows(2).enumerate() {
            let [gain, seen] = [0, 1].map(|i| (two[1][i] - two[0][i]).abs());
            assert!(
                gain < 0.4 && seen < 0.25,
                "{gain} {seen} at minute {minute}, {day}"
            );
        }
    }
}
