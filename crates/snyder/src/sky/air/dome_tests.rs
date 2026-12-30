use glam::{DVec3, Vec3};

use super::light_tests::{clear, toward};
use super::{Air, SUN_INTENSITY};

#[test]
fn the_zenith_is_blue_at_noon_and_at_dusk() {
    let air = clear();
    let zenith = |height| air.dome(toward(height, 270.0), 1.0).radiance(DVec3::Y);
    let (noon, dusk) = (zenith(60.0), zenith(-5.0));
    assert!(noon.z > 1.8 * noon.y && noon.y > 1.8 * noon.x, "{noon}");
    assert!(dusk.z > 1.3 * dusk.x.max(dusk.y), "{dusk}");
    assert!(dusk.z > 1e-4 * noon.z && dusk.z < 0.01 * noon.z, "{dusk}");
}

#[test]
fn the_glow_of_a_set_sun_is_red_and_on_its_side() {
    let dome = clear().dome(toward(-5.0, 270.0), 1.0);
    let glow = dome.radiance(toward(2.0, 270.0));
    assert!(glow.x > 2.0 * glow.y && glow.y > 2.0 * glow.z, "{glow}");
    let behind = dome.radiance(toward(2.0, 90.0));
    assert!(glow.x > 20.0 * behind.x, "{behind}");
}

/// The first bounce, against the paper's integral worked apart from this code at 1500 steps
/// along the view and 400 toward the sun.
#[test]
fn the_dome_holds_the_integral_along_a_ray() {
    let air = clear();
    for (view, height, once) in [
        (90.0, 60.0, DVec3::new(0.008_291, 0.015_916, 0.032_150)),
        (5.0, 5.0, DVec3::new(0.224_05, 0.130_92, 0.051_46)),
        (30.0, -3.0, DVec3::new(0.001_231, 0.000_774, 0.001_187)),
    ] {
        let light = toward(height, 0.0);
        let ours = air.dome(light, 1.0).bounces(toward(view, 0.0))[0] * SUN_INTENSITY;
        let off = ((ours - once) / once).abs().max_element();
        assert!(off < 0.03, "{ours} for {once}");
    }
}

#[test]
fn the_sky_is_brightest_round_the_sun_and_the_same_either_side() {
    let dome = clear().dome(toward(30.0, 100.0), 1.0);
    let near = dome.radiance(toward(31.0, 100.0)).x;
    let across = dome.radiance(toward(30.0, 280.0)).x;
    assert!(near > 4.0 * across, "{near} {across}");
    let [left, right] = [60.0, 140.0].map(|b| dome.radiance(toward(20.0, b)));
    assert!(left.abs_diff_eq(right, 1e-6), "{left} {right}");
}

/// The ground is near under an eye at sea level, so it ends in a line; from an airliner the far
/// ground is lost in the air before it ends.
#[test]
fn the_ground_ends_at_the_horizon() {
    let sides = |altitude: f64, below: f64| {
        let dome = Air::new(altitude, 1.0, Vec3::splat(0.3)).dome(toward(40.0, 90.0), 1.0);
        let dip = (6360.0 / (6360.0 + (altitude / 1000.0).max(0.001))).acos();
        [1e-6, -below].map(|by| dome.radiance(toward(by - dip.to_degrees(), 80.0)))
    };
    let [sky, edge] = sides(0.0, 1e-6);
    let [_, near] = sides(0.0, 10.0);
    assert!(edge.abs_diff_eq(near, 0.15 * near.y), "{edge} {near}");
    assert!(sky.z > 1.3 * edge.z, "{sky} {edge}");
    let [sky, edge] = sides(12_000.0, 1e-6);
    assert!(sky.abs_diff_eq(edge, 0.1 * sky.y), "{sky} {edge}");
}

#[test]
fn the_ground_shows_its_colour_and_lights_the_air() {
    let dome = |ground| Air::new(0.0, 1.0, ground).dome(toward(60.0, 0.0), 1.0);
    let (green, black) = (dome(Vec3::new(0.0, 0.5, 0.0)), dome(Vec3::ZERO));
    let down = green.radiance(DVec3::NEG_Y);
    assert!(down.y > 10.0 * down.x.max(down.z), "{down}");
    // Albedo over pi, of the sun and the sky on level ground.
    assert!(
        (down.y - 0.5 / std::f32::consts::PI * 1.25).abs() < 0.03,
        "{down}"
    );
    assert!(green.radiance(DVec3::Y).y > 1.02 * black.radiance(DVec3::Y).y);
}

#[test]
fn a_moon_lights_the_same_sky_dimmer_and_haze_whitens_it() {
    let (air, light, view) = (clear(), toward(40.0, 0.0), toward(20.0, 180.0));
    let sun = air.dome(light, 1.0).radiance(view);
    let moon = air.dome(light, 2.5e-6).radiance(view);
    assert!((moon * 4e5).abs_diff_eq(sun, 1e-5), "{moon}");
    let hazy = Air::new(0.0, 10.0, Vec3::splat(0.3))
        .dome(light, 1.0)
        .radiance(view);
    assert!(hazy.x / hazy.z > 1.2 * sun.x / sun.z, "{hazy}");
}

#[test]
fn the_same_sky_comes_out_of_any_thread() {
    let sky = || {
        let dome = Air::new(120.0, 2.0, Vec3::splat(0.2)).dome(toward(3.0, 250.0), 1.0);
        let views = (0..500).map(|i| toward(f64::from(i) * 0.36 - 90.0, f64::from(i) * 7.0));
        let bits = |view| dome.radiance(view).to_array().map(f32::to_bits);
        views.map(bits).collect::<Vec<_>>()
    };
    let alone = sky();
    let threads = std::thread::scope(|s| [0; 3].map(|_| s.spawn(sky)).map(|t| t.join().unwrap()));
    assert!(threads.iter().all(|one| *one == alone));
}

#[test]
fn no_air_light_or_view_gives_a_light_that_is_none() {
    for (altitude, haze) in [
        (-500.0, 0.0),
        (20_000.0, 1.0),
        (0.0, f64::INFINITY),
        (f64::NAN, f64::NAN),
    ] {
        let air = Air::new(altitude, haze, Vec3::new(2.0, -1.0, f32::NAN));
        for light in [DVec3::Y, toward(0.0, 0.0), DVec3::NEG_Y, DVec3::NAN] {
            let dome = air.dome(light, 1.0);
            for view in [DVec3::Y, DVec3::NEG_Y, DVec3::X, light, DVec3::ZERO] {
                let seen = dome.radiance(view);
                assert!(seen.is_finite() && seen.min_element() >= 0.0, "{seen}");
            }
        }
    }
}
