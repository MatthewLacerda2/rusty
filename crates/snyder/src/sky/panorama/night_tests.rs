use super::tests::{baked, options};
use super::*;

const FULL_MOON: &str = "2026-12-24T00:00Z";
const NEW_MOON: &str = "2026-08-13T00:00Z";

/// The mean of the upper half, green.
fn sky_light(image: &image::Rgb32FImage) -> f32 {
    let rows = image.height() / 2;
    let texels = image.enumerate_pixels().filter(|(_, y, _)| *y < rows);
    texels.map(|(.., p)| p.0[1]).sum::<f32>() / (rows * image.width()) as f32
}

fn no_moon(datetime: &str, width: u32) -> Options {
    Options {
        moon_disc: false,
        ..options(datetime, width)
    }
}

#[test]
fn a_high_full_moon_lights_the_ground_and_a_moonless_night_is_darker() {
    let (moonlit, bright) = baked(no_moon(FULL_MOON, 64), "full.hdr");
    let (moonless, dark) = baked(no_moon(NEW_MOON, 64), "new.hdr");
    assert_eq!(moonlit.light, Body::Moon);
    let light = moonlit.lit_by().intensity;
    assert!((0.04..0.06).contains(&light), "{light}");
    assert_eq!(moonlit.gain, moonless.gain);
    assert!((moonlit.gain - 15_000.0).abs() < 1.0);
    assert!(moonless.lit_by().intensity < 0.01 * light, "{moonless:?}");
    assert!(sky_light(&dark) < 0.2 * sky_light(&bright));
    assert!(sky_light(&dark) > 0.0);
}

#[test]
fn one_gain_is_over_the_picture_the_lights_and_the_horizon() {
    let bake = |gain| {
        let gain = Some(gain);
        baked(
            Options {
                gain,
                ..no_moon(FULL_MOON, 64)
            },
            "gain.exr",
        )
    };
    let ((one, dim), (ten, bright)) = (bake(1000.0), bake(10_000.0));
    let [one_moon, ten_moon] = [&one, &ten].map(|sky| sky.moon.light.intensity);
    for (what, ratio) in [
        ("gain", ten.gain / one.gain),
        ("moon", ten_moon / one_moon),
        ("horizon", ten.horizon.y / one.horizon.y),
        ("picture", sky_light(&bright) / sky_light(&dim)),
    ] {
        assert!((ratio - 10.0).abs() < 0.01, "{what}: {ratio}");
    }
}

#[test]
fn a_city_lights_the_night_and_drowns_by_day() {
    let bake = |datetime, light_pollution| {
        let base = no_moon(datetime, 64);
        let (sky, image) = baked(
            Options {
                light_pollution,
                ..base
            },
            "city.exr",
        );
        (sky.horizon.x, sky_light(&image))
    };
    let (dark, city) = (bake(NEW_MOON, 0.0), bake(NEW_MOON, 1.0));
    assert!(city.0 > 0.05 && city.0 > 20.0 * dark.0, "{city:?} {dark:?}");
    assert!((0.01..0.06).contains(&city.1), "{city:?}");
    let noon = "2026-06-21T12:00Z";
    let (clear, smog) = (bake(noon, 0.0), bake(noon, 1.0));
    assert!((smog.1 / clear.1 - 1.0).abs() < 1e-3, "{smog:?} {clear:?}");
}

#[test]
fn the_drawn_moon_stands_where_its_light_comes_from() {
    let brightest = |moon_disc| {
        let base = options(FULL_MOON, 1024);
        let (sky, image) = baked(Options { moon_disc, ..base }, "moon.exr");
        let texels = image.enumerate_pixels();
        let (x, y, light) = texels
            .max_by(|a, b| a.2 .0[1].total_cmp(&b.2 .0[1]))
            .unwrap();
        let [down, round] = [y, x].map(|at| (f64::from(at) + 0.5) * TAU / 1024.0);
        let off = toward(down, round - PI).angle_between(sky.moon.light.toward.as_dvec3());
        (off, light.0[1])
    };
    let (off, light) = brightest(true);
    assert!(off < 1.5 * TAU / 1024.0, "{off}");
    assert!((300.0..1500.0).contains(&light), "{light}");
    assert!(brightest(false).1 < 1.0);
}

/// More stars, more light; and as much of it at any size.
#[test]
fn a_smaller_bake_has_the_same_stars_light() {
    let bake = |stars, width| {
        let base = no_moon(NEW_MOON, width);
        let (_, image) = baked(Options { stars, ..base }, "stars.exr");
        let step = PI / f64::from(image.height());
        let texels = image.enumerate_pixels();
        let light = texels.map(|(_, y, p)| f64::from(p.0[1]) * ((f64::from(y) + 0.5) * step).sin());
        light.sum::<f64>() * step * step
    };
    let [small, large] = [128, 1024].map(|width| bake(60_000, width) - bake(1, width));
    assert!(
        small > 0.0 && (small / large - 1.0).abs() < 0.03,
        "{small} {large}"
    );
}

#[test]
fn a_night_is_the_same_bytes_twice_and_another_seed_another_sky() {
    let bake = |seed| {
        let base = options(NEW_MOON, 256);
        let stars = 20_000;
        baked(
            Options {
                seed,
                stars,
                ..base
            },
            "seed.exr",
        )
        .1
    };
    let (one, two) = (bake(1), bake(2));
    assert!(one == bake(1) && one != two);
}
