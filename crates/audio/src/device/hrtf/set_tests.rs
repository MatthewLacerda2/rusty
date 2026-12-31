use glam::Vec3;

use super::set::HeadSet;

pub(super) fn set(rate: u32) -> HeadSet {
    HeadSet::embedded(rate).expect("the embedded set parses")
}

/// Both ears' filters and delays for `direction`.
pub(super) fn at(set: &HeadSet, direction: Vec3) -> (Vec<f32>, Vec<f32>, [f32; 2]) {
    let (mut l, mut r) = (vec![0.0; set.taps()], vec![0.0; set.taps()]);
    let delays = set.blend(direction.normalize(), 1.0, &mut l, &mut r);
    (l, r, delays)
}

pub(super) fn gain(filter: &[f32], hz: f32, rate: f32) -> f32 {
    let w = std::f32::consts::TAU * hz / rate;
    let (re, im) = filter
        .iter()
        .enumerate()
        .fold((0.0, 0.0), |(re, im), (n, h)| {
            let (s, c) = (w * n as f32).sin_cos();
            (re + h * c, im - h * s)
        });
    f32::hypot(re, im)
}

#[test]
fn a_direction_on_the_median_plane_is_the_same_in_both_ears() {
    let set = set(48_000);
    for degrees in (-180..180).step_by(7) {
        let (y, z) = (degrees as f32).to_radians().sin_cos();
        let (l, r, delays) = at(&set, Vec3::new(0.0, y, z));
        for (a, b) in l.iter().zip(&r) {
            assert!((a - b).abs() < 1e-5, "{degrees}°: {a} against {b}");
        }
        assert!(
            (delays[0] - delays[1]).abs() < 1e-3,
            "{degrees}°: {delays:?}"
        );
    }
}

#[test]
fn the_blend_moves_without_a_step_around_every_circle() {
    let set = set(48_000);
    for elevation in [-80.0f32, -40.0, -13.0, 0.0, 47.0, 55.0, 85.0, 90.0] {
        let (up, flat) = elevation.to_radians().sin_cos();
        let around = |step: i32| {
            let (x, z) = (step as f32 * 0.1).to_radians().sin_cos();
            at(&set, Vec3::new(x * flat, up, z * flat))
        };
        let mut last = around(0);
        for step in 1..=3600 {
            let next = around(step);
            for (a, b) in last.0.iter().zip(&next.0) {
                assert!((a - b).abs() < 0.05, "{elevation}° at {step}: {a} to {b}");
            }
            assert!(
                (last.2[0] - next.2[0]).abs() < 0.5,
                "{elevation}° at {step}"
            );
            last = next;
        }
    }
}

#[test]
fn no_amount_of_filter_is_an_exact_pass_through() {
    let set = set(48_000);
    let (mut l, mut r) = (vec![9.0; set.taps()], vec![9.0; set.taps()]);
    assert_eq!(set.blend(Vec3::X, 0.0, &mut l, &mut r), [0.0; 2]);
    let mut unit = vec![0.0; set.taps()];
    unit[0] = 1.0;
    assert_eq!((l, r), (unit.clone(), unit));
}

#[test]
fn another_device_rate_keeps_the_response_and_the_delay_in_time() {
    let base = set(48_000);
    assert_eq!(base.taps(), 128);
    let direction = Vec3::new(1.0, 0.2, 0.4);
    let (l, r, delays) = at(&base, direction);
    for rate in [44_100u32, 96_000, 192_000] {
        let other = set(rate);
        let (ol, or, od) = at(&other, direction);
        for hz in [300.0, 1_000.0, 4_000.0, 9_000.0] {
            for (a, b) in [(&l, &ol), (&r, &or)] {
                let (a, b) = (gain(a, hz, 48_000.0), gain(b, hz, rate as f32));
                let db = 20.0 * (b / a).log10();
                assert!(db.abs() < 1.5, "{rate} Hz at {hz}: {db} dB");
            }
        }
        for (d, o) in delays.iter().zip(od) {
            let seconds = (d / 48_000.0 - o / rate as f32).abs();
            assert!(seconds < 2e-6, "{rate} Hz: {seconds}");
        }
    }
}

#[test]
fn the_blend_moves_without_a_step_from_below_to_above() {
    let set = set(48_000);
    for azimuth in [0.0f32, 37.0, 90.0, 181.0] {
        let (side, ahead) = azimuth.to_radians().sin_cos();
        let up = |step: i32| {
            let (y, flat) = (step as f32 * 0.1).to_radians().sin_cos();
            at(&set, Vec3::new(side * flat, y, ahead * flat))
        };
        let mut last = up(-900);
        for step in -899..=900 {
            let next = up(step);
            for (a, b) in last.0.iter().zip(&next.0) {
                assert!((a - b).abs() < 0.05, "{azimuth}° at {step}: {a} to {b}");
            }
            last = next;
        }
    }
}
