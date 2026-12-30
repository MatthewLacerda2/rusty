use std::f64::consts::{PI, TAU};

use glam::{DVec3, Vec3};

use super::*;
use crate::sky::air::toward;
use crate::sky::{Moment, Place};

const NIGHT: &str = "2026-12-10T00:00Z";

fn almanac() -> Almanac {
    let place = Place::new(45.0, 0.0, 0.0).unwrap();
    Almanac::new(&place, &Moment::parse(NIGHT).unwrap())
}

fn air() -> Air {
    Air::new(0.0, 1.0, Vec3::splat(0.3))
}

/// All a list of texels gives, and the middle of it.
fn whole(splats: &[Splat], size: Size) -> (DVec3, DVec3) {
    let step = TAU / f64::from(size.width);
    splats
        .iter()
        .fold((DVec3::ZERO, DVec3::ZERO), |(light, middle), s| {
            let down = (f64::from(s.y) + 0.5) * step;
            let given = s.light.as_dvec3() * step * step * down.sin();
            let view = toward(down, (f64::from(s.x) + 0.5) * step - PI);
            (light + given, middle + view * given.x)
        })
}

/// In the middle of the sky, on the seam behind it, by the zenith, on it, and by the nadir.
#[test]
fn a_star_gives_all_its_light_where_it_stands_at_any_size() {
    let light = DVec3::new(3.0, 2.0, 1.0) * 1e-9;
    for star in [
        toward(1.1, 0.4),
        toward(1.1, PI - 1e-5),
        toward(1.1, -PI + 1e-5),
        toward(2e-3, 2.0),
        DVec3::Y,
        toward(PI - 1e-3, 1.0),
    ] {
        for width in [32, 1440, 8192] {
            let size = Size::new(width, width / 2);
            let mut splats = Vec::new();
            spread(star, light, size, &mut splats);
            let (given, middle) = whole(&splats, size);
            let off = (given / light - 1.0).abs().max_element();
            assert!(off < 1e-5, "{off} at {star}, {width} wide");
            let texel = TAU / f64::from(width);
            let away = middle.normalize().angle_between(star);
            assert!(away < 0.5 * texel, "{away} at {star}, {width} wide");
            assert!(splats.iter().all(|s| s.x < width && s.y < width / 2));
            let mut places: Vec<_> = splats.iter().map(|s| (s.y, s.x)).collect();
            places.sort_unstable();
            places.dedup();
            assert_eq!(places.len(), splats.len(), "a texel twice at {star}");
        }
    }
}

#[test]
fn only_what_is_up_and_not_hidden_is_drawn_and_none_at_all_for_no_stars() {
    let (air, almanac) = (air(), almanac());
    let size = Size::new(512, 256);
    let stars =
        |count, hidden: fn(DVec3) -> bool| Stars::new(&air, &almanac, (count, 0), size, hidden).0;
    let all = stars(NAKED_EYE + 2000, |_| false);
    assert!(
        all.iter().all(|splat| splat.y <= 129),
        "none under the horizon"
    );
    assert!(stars(NAKED_EYE + 2000, |star| star.x > 0.0).len() < all.len() * 2 / 3);
    assert!(stars(0, |_| false).is_empty());
    let jupiter = almanac.planets.jupiter;
    assert!(jupiter.direction.y > 0.3, "{jupiter:?}");
    let drawn = stars(1, |_| false);
    let near = drawn.iter().max_by(|a, b| a.light.x.total_cmp(&b.light.x));
    let near = near.unwrap();
    let step = TAU / 512.0;
    let there = toward(
        (f64::from(near.y) + 0.5) * step,
        (f64::from(near.x) + 0.5) * step - PI,
    );
    assert!(there.angle_between(jupiter.direction) < step, "{near:?}");
}

#[test]
fn a_blue_star_is_blue_an_orange_one_orange_and_a_sun_white() {
    let [blue, sun, orange] = [-0.2, 0.65, 1.6].map(color);
    assert!(
        blue.z > 1.3 * blue.x && orange.x > 2.0 * orange.z,
        "{blue} {orange}"
    );
    assert!((sun / sun.y - 1.0).abs().max_element() < 0.05, "{sun}");
}

#[test]
fn a_made_up_sky_turns_with_the_hour_and_the_place() {
    let size = Size::new(1024, 512);
    let brightest = |latitude, time: &str| {
        let place = Place::new(latitude, 0.0, 0.0).unwrap();
        let almanac = Almanac::new(&place, &Moment::parse(time).unwrap());
        let up = made::stars(200, 0).map(|star| almanac.star(star.place[0], star.place[1]));
        let up: Vec<_> = up.collect();
        let drawn = Stars::new(&air(), &almanac, (200, 0), size, |_| false).0;
        (up, drawn.len())
    };
    let (evening, _) = brightest(45.0, "2026-12-10T00:00Z");
    // A sidereal day later the same sky; six hours later or from the south, another.
    let (next, _) = brightest(45.0, "2026-12-10T23:56:04Z");
    let (later, drawn) = brightest(45.0, "2026-12-10T06:00Z");
    let (south, _) = brightest(-45.0, "2026-12-10T00:00Z");
    let moved = |sky: &[DVec3]| {
        let apart = evening.iter().zip(sky).map(|(a, b)| a.angle_between(*b));
        apart.sum::<f64>() / evening.len() as f64
    };
    assert!(moved(&next) < 1e-3, "{}", moved(&next));
    assert!(moved(&later) > 0.5 && moved(&south) > 0.5);
    assert!(drawn > 0);
}
