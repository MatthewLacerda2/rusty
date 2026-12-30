use glam::Vec3;

use super::tests::{baked, options};
use super::*;
use crate::bands::with_bands;
use crate::sky::Weather;

const NOON: &str = "2026-06-21T12:00:00Z";

fn cloudy(datetime: &str, width: u32, clouds: f64) -> Options {
    Options {
        clouds: Some(clouds),
        ..options(datetime, width)
    }
}

#[test]
fn no_cloud_is_the_clear_sky_texel_for_texel() {
    let bake = |weather, clouds| {
        let base = options("2026-12-24T00:00Z", 128);
        let sky = Options {
            weather,
            clouds,
            ..base
        };
        baked(sky, "clear.exr")
    };
    let (clear, none) = (bake(Weather::Clear, None), bake(Weather::Fair, Some(0.0)));
    assert!(clear.1 == none.1);
    assert_eq!(clear.0, none.0);
    assert!(bake(Weather::Fair, None).1 != clear.1);
}

#[test]
fn clouds_are_the_same_on_any_number_of_threads_and_move_with_the_seed() {
    let bake = |bands, seed| {
        let base = cloudy(NOON, 64, 0.5);
        with_bands(bands, || baked(Options { seed, ..base }, "threads.exr"))
    };
    let (one, moved) = (bake(1, 1), bake(3, 2));
    assert!(one.1 == bake(3, 1).1 && one.1 != moved.1);
    assert_eq!(one.0.sun.toward, moved.0.sun.toward);
}

#[test]
fn an_overcast_puts_the_sun_out_and_leaves_the_sky_to_light_the_scene() {
    let [clear, overcast] = [0.0, 1.0].map(|clouds| baked(cloudy(NOON, 64, clouds), "out.exr"));
    assert_eq!(overcast.0.light, Body::Sun);
    assert!(overcast.0.sun.intensity < 1e-3 * clear.0.sun.intensity);
    let brightest = |image: &image::Rgb32FImage| image.pixels().map(|p| p.0[1]).fold(0.0, f32::max);
    assert!(brightest(&clear.1) > 10.0 && brightest(&overcast.1) < 1.0);
    let ground = |image: &image::Rgb32FImage| image.get_pixel(5, 28).0[1];
    let left = ground(&overcast.1) / ground(&clear.1);
    assert!((0.05..0.6).contains(&left), "{left}");
}

#[test]
fn the_horizon_has_the_clouds_in_it_and_they_end_in_no_line() {
    let (sky, image) = baked(cloudy(NOON, 512, 1.0), "line.exr");
    let row = |y| {
        let texels = (0..512).map(|x| Vec3::from(image.get_pixel(x, y).0));
        texels.sum::<Vec3>() / 512.0
    };
    // Texels of 0.7 degrees: the last over the horizon has its middle where the fog is measured.
    let off = (sky.horizon / row(127) - 1.0).abs().max_element();
    assert!(off < 0.1, "{off}: {} for {}", sky.horizon, row(127));
    for y in 120..127 {
        let step = (row(y + 1) / row(y) - 1.0).abs().max_element();
        assert!(step < 0.15, "{step} under row {y}");
    }
}

#[test]
fn a_set_sun_reddens_the_clouds_and_a_moon_whitens_them() {
    let red = |datetime| {
        let (sky, _) = baked(cloudy(datetime, 32, 0.8), "hour.exr");
        sky.horizon.x / sky.horizon.z
    };
    let [noon, dusk, moon] = [NOON, "2026-06-21T19:40Z", "2026-12-24T00:00Z"].map(red);
    assert!(
        dusk > 3.0 * noon && moon < 1.5 * noon,
        "{noon} {dusk} {moon}"
    );
}

#[test]
fn clouds_hide_the_stars() {
    let brightest = |clouds| {
        let base = cloudy("2026-08-13T00:00Z", 256, clouds);
        let (_, image) = baked(
            Options {
                gain: Some(1e6),
                ..base
            },
            "hidden.exr",
        );
        image.pixels().map(|p| p.0[1]).fold(0.0, f32::max)
    };
    let (clear, hidden) = (brightest(0.0), brightest(1.0));
    assert!(clear > 0.03 && hidden < 0.02 * clear, "{hidden} of {clear}");
}
