use glam::Vec3;

use super::*;

pub fn options(datetime: &str, width: u32) -> Options {
    Options {
        datetime: datetime.into(),
        size: [width, width / 2],
        ..Options::default()
    }
}

pub fn baked(options: Options, name: &str) -> (Sky, image::Rgb32FImage) {
    let path = rusty_test_support::temp::dir().join(name);
    let bake = SkyBake::new(options, path.to_str().unwrap()).unwrap();
    let sky = bake.write().unwrap();
    assert_eq!(sky.path, bake.path());
    (sky, image::open(bake.path()).unwrap().to_rgb32f())
}

const NOON: &str = "2026-06-21T12:00:00Z";
const LATE: &str = "2026-06-21T18:50:00Z";
const SUNK: &str = "2026-06-27T20:00:00Z";
const DUSK: &str = "2026-06-21T20:10:00Z";

/// The middle of the drawn disc, weighed by its light.
fn drawn(image: &image::Rgb32FImage) -> glam::DVec3 {
    let size = Size::new(image.width(), image.height());
    let brightest = image.pixels().map(|p| p.0[0]).fold(0.0, f32::max);
    let lit = image
        .enumerate_pixels()
        .filter(|(.., p)| p.0[0] > brightest / 50.0);
    let toward = lit.map(|(x, y, p)| {
        let down = (f64::from(y) + 0.5) / f64::from(size.height) * PI;
        let round = (f64::from(x) + 0.5) / f64::from(size.width) * TAU - PI;
        toward(down, round) * down.sin() * f64::from(p.0[0])
    });
    toward.sum::<glam::DVec3>().normalize()
}

#[test]
fn the_light_points_at_the_drawn_sun() {
    // The last: under level and over the horizon, with a near full moon up.
    for (time, altitude) in [(NOON, 0.0), (LATE, 0.0), (SUNK, 10_000.0)] {
        let base = options(time, 1024);
        let (sky, image) = baked(Options { altitude, ..base }, "aim.exr");
        assert_eq!(sky.light, Body::Sun, "{time}: {sky:?}");
        assert_eq!(sky.sun.toward.y < -0.02, time == SUNK, "{sky:?}");
        let turned = rusty_turn(sky.sun.rotation);
        let texel = TAU / 1024.0;
        let off = [sky.sun.toward, turned].map(|v| v.as_dvec3().angle_between(drawn(&image)));
        assert!(off[0] < texel && off[1] < texel, "{off:?} at {time}");
    }
}

/// Toward the light of a directional light at these Euler degrees: against its -Z.
fn rusty_turn(degrees: Vec3) -> Vec3 {
    let [x, y, z] = degrees.to_array().map(f32::to_radians);
    glam::Quat::from_euler(glam::EulerRot::YXZ, y, x, z) * Vec3::Z
}

#[test]
fn the_sky_and_its_light_follow_the_hour() {
    let [noon, late, dusk] = [NOON, LATE, DUSK].map(|time| {
        let (sky, image) = baked(options(time, 64), "hour.hdr");
        (sky, *image.get_pixel(0, 2))
    });
    assert!((noon.0.sun.intensity - 1.4).abs() < 0.05, "{:?}", noon.0);
    assert!(late.0.sun.intensity < 0.8 * noon.0.sun.intensity);
    assert!(late.0.sun.color.z < 0.5 * noon.0.sun.color.z);
    assert!(late.0.horizon.x > late.0.horizon.z && noon.0.horizon.x < noon.0.horizon.z);
    assert!(noon.1 .0[2] > late.1 .0[2] && late.1 .0[2] > dusk.1 .0[2]);
    assert!(dusk.1 .0[2] > 0.0, "a twilight");
}

#[test]
fn once_it_has_set_the_sun_gives_way_to_the_moon_and_nothing_shines_from_under_the_horizon() {
    // 2026-06-27: the moon is near full and up at dusk.
    let (sky, _) = baked(options("2026-06-27T22:00:00Z", 32), "moon.hdr");
    assert!(sky.sun.toward.y < 0.0 && sky.sun.intensity == 0.0);
    assert!(sky.sun.rotation.x.abs() < 0.05, "at the horizon: {sky:?}");
    assert_eq!(sky.light, Body::Moon);
    assert_eq!(sky.lit_by(), &sky.moon.light);
    assert!(sky.moon.phase > 0.9 && sky.moon.light.intensity > 0.0);
    let (day, _) = baked(options("2026-06-27T12:00:00Z", 32), "day.hdr");
    assert_eq!((day.light, day.lit_by()), (Body::Sun, &day.sun));
}

#[test]
fn the_horizon_is_the_one_seen_from_an_altitude() {
    let base = options(NOON, 1024);
    let (sky, image) = baked(
        Options {
            altitude: 10_000.0,
            ..base
        },
        "high.exr",
    );
    // Half a degree over a horizon 3.2 degrees under level.
    let row = (0..1024).map(|x| Vec3::from(image.get_pixel(x, 263).0));
    let seen = row.sum::<Vec3>() / 1024.0;
    let off = (sky.horizon / seen - 1.0).abs().max_element();
    assert!(off < 0.03, "{off}: {} for {seen}", sky.horizon);
}

#[test]
fn the_ground_and_the_haze_show() {
    let bake = |haze, ground| {
        let base = options(NOON, 32);
        let (_, image) = baked(
            Options {
                haze,
                ground,
                ..base
            },
            "knobs.exr",
        );
        (*image.get_pixel(3, 7), *image.get_pixel(3, 12))
    };
    let grey = bake(1.0, Vec3::splat(0.3));
    let red = bake(1.0, Vec3::new(0.9, 0.0, 0.0));
    let dusty = bake(20.0, Vec3::splat(0.3));
    assert!(red.1 .0[0] > 2.0 * grey.1 .0[0], "{red:?} for {grey:?}");
    let blue = |texel: image::Rgb<f32>| texel.0[2] / texel.0[0];
    assert!(blue(dusty.0) < 0.8 * blue(grey.0), "{dusty:?} for {grey:?}");
}

#[test]
fn a_bad_option_is_refused_by_name() {
    let refused = |change: fn(&mut Options)| {
        let mut bad = options(NOON, 32);
        change(&mut bad);
        SkyBake::new(bad, "sky.hdr").err().expect("refused")
    };
    for (name, error) in [
        ("haze", refused(|o| o.haze = -1.0)),
        ("haze", refused(|o| o.haze = f64::NAN)),
        ("ground", refused(|o| o.ground.y = 1.5)),
        ("latitude", refused(|o| o.latitude = 91.0)),
        ("datetime", refused(|o| o.datetime = "noon".into())),
        ("size 32x32", refused(|o| o.size = [32, 32])),
        ("size 0x0", refused(|o| o.size = [0, 0])),
    ] {
        assert!(error.contains(name), "{name}: {error}");
    }
    let json = serde_json::json!({ "clouds": 0.3 });
    let error = serde_json::from_value::<Options>(json).unwrap_err();
    assert!(error.to_string().contains("clouds"), "{error}");
}
