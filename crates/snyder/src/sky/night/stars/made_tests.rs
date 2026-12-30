use glam::DVec3;

use super::made::{stars, NAKED_EYE};
use super::Star;
use crate::sky::night::milky_way::galactic;

/// Of the sky within a tenth of the galaxy's plane, which is a tenth of it.
fn share_by_the_plane(stars: &[Star]) -> f64 {
    let galaxy = galactic();
    let near = stars.iter().filter(|star| {
        let [ra, dec] = star.place.map(f64::to_radians);
        let there = DVec3::new(dec.cos() * ra.cos(), dec.cos() * ra.sin(), dec.sin());
        (galaxy * there).z.abs() < 0.1
    });
    near.count() as f64 / stars.len() as f64
}

#[test]
fn there_are_as_many_of_each_magnitude_as_in_the_real_sky() {
    let stars: Vec<_> = stars(100_000, 0).collect();
    assert_eq!(stars.len(), 100_000);
    assert_eq!(stars[0].magnitude, -1.46);
    assert!(stars
        .windows(2)
        .all(|two| two[0].magnitude < two[1].magnitude));
    for (limit, count) in [
        (0.0, 4),
        (1.0, 15),
        (2.0, 48),
        (4.0, 513),
        (6.0, 4_800),
        (6.5, 9_100),
        (8.5, 91_000),
    ] {
        let brighter = stars.partition_point(|star| star.magnitude < limit + 1e-3);
        let off = brighter as f64 / f64::from(count) - 1.0;
        assert!(off.abs() < 0.01, "{brighter} down to {limit}, not {count}");
    }
}

#[test]
fn the_faint_ones_crowd_the_milky_way_and_the_bright_ones_less() {
    let (mut bright, mut faint) = (Vec::new(), Vec::new());
    for seed in 0..20 {
        let all: Vec<_> = stars(20_000, seed).collect();
        bright.extend_from_slice(&all[..171]);
        faint.extend_from_slice(&all[9_100..]);
    }
    let [bright, faint] = [bright, faint].map(|stars| share_by_the_plane(&stars));
    assert!((0.09..0.15).contains(&bright), "{bright}");
    assert!((0.17..0.3).contains(&faint), "{faint}");
}

#[test]
fn their_colours_are_a_real_skys() {
    let stars: Vec<_> = stars(NAKED_EYE, 0).collect();
    let share = |from: f64, to: f64| {
        let within = |star: &&Star| (from..to).contains(&star.color_index);
        stars.iter().filter(within).count() as f64 / stars.len() as f64
    };
    for (what, share, real) in [
        ("blue and white", share(-0.4, 0.29), 0.42),
        ("yellow", share(0.29, 0.95), 0.27),
        ("orange", share(0.95, 1.45), 0.25),
        ("red", share(1.45, 2.0), 0.06),
    ] {
        assert!((share - real).abs() < 0.02, "{what}: {share}");
    }
}

#[test]
fn a_seed_is_one_sky_and_fewer_stars_are_its_brightest() {
    let sky = |count, seed| stars(count, seed).collect::<Vec<_>>();
    let all = sky(1_000, 7);
    assert_eq!(sky(100, 7), all[..100]);
    assert_ne!(sky(1, 8)[0].place, all[0].place);
    assert!(sky(0, 7).is_empty());
}
