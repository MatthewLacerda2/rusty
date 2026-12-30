use glam::{DVec3, Vec3};

use super::tests::{baked, options};
use super::*;

/// What the disc alone gives a surface that faces it, over every texel of a panorama.
fn cast(air: &Air, light: DVec3, width: u32) -> DVec3 {
    let disc = air.disc(light, 1.0);
    let step = TAU / f64::from(width);
    let mut whole = DVec3::ZERO;
    for y in 0..width / 2 {
        let down = [y, y + 1].map(|y| f64::from(y) * step);
        if !disc.reaches(down) {
            continue;
        }
        let area = (down[0].cos() - down[1].cos()) * step;
        for x in 0..width {
            let round = [x, x + 1].map(|x| f64::from(x) * step - PI);
            whole += disc.over(&Patch { down, round }) * area;
        }
    }
    whole
}

fn at(height: f64, round: f64) -> DVec3 {
    toward((90.0 - height).to_radians(), round.to_radians())
}

#[test]
fn the_disc_adds_up_to_the_light_it_casts_at_every_size() {
    let level = [(65.0, 40.0), (89.9, 10.0), (8.0, 179.95), (0.1, 30.0)];
    // 3.2 degrees of sky under level: a sun there, and one half set.
    let high = [(0.0, 30.0), (-1.5, 30.0), (-3.21, 30.0)];
    let cases = level.map(|c| (0.0, c)).into_iter();
    for (altitude, (height, round)) in cases.chain(high.map(|c| (10_000.0, c))) {
        let air = Air::new(altitude, 1.0, Vec3::splat(0.3));
        let light = at(height, round);
        let sun = air.ground_light(light, 1.0);
        let want = (sun.color * sun.intensity).as_dvec3();
        for width in [32, 512, 2048] {
            let off = (cast(&air, light, width) / want - 1.0).abs().max_element();
            assert!(
                off < 0.03,
                "{off} at {height} degrees, {altitude} m, {width} wide"
            );
        }
    }
}

#[test]
fn a_setting_disc_is_cut_by_the_horizon() {
    let air = Air::new(0.0, 1.0, Vec3::splat(0.3));
    let [up, half, set] = [2.0, 0.0, -0.3].map(|height| cast(&air, at(height, 30.0), 1024).x);
    assert!(half > 0.1 * up && half < 0.6 * up, "{half} of {up}");
    assert_eq!(set, 0.0);
}

#[test]
fn the_sun_disc_is_drawn_or_not() {
    let brightest = |sun_disc| {
        let base = options("2026-06-21T12:00:00Z", 1024);
        let (_, image) = baked(Options { sun_disc, ..base }, "disc.hdr");
        image.pixels().map(|p| p.0[0]).fold(0.0, f32::max)
    };
    let (drawn, left_out) = (brightest(true), brightest(false));
    assert!(drawn > 15_000.0 && drawn <= 65_504.0, "{drawn}");
    assert!(left_out < 10.0, "{left_out}");
}
