//! What a tick does of it, and what the rest waits with.

use super::super::{RAYS, WAITING};
use super::*;
use HearingMode::Paths;

/// A crowd in the next room, a few points of which none sees past the doorway.
fn crowd(level: &mut Level, n: usize) {
    for k in 0..n {
        level.bot(
            11.0 + (k % 8) as f32,
            3.5 + (k / 8) as f32 * 0.4,
            Paths,
            60.0,
        );
    }
}

#[test]
fn one_no_perceiver_could_reach_costs_nothing() {
    let mut level = Level::new(2);
    level.bot(15.0, 5.0, Paths, 9.0);
    level.noise(5.0, 8.0, None);
    assert!(level.noises.is_empty());
    assert!(level.tick().is_empty());
    assert_eq!(level.rays.get(), 0);
}

#[test]
fn a_tick_stops_at_its_rays_and_the_rest_are_heard_in_the_order_made() {
    let mut level = Level::new(2);
    crowd(&mut level, 64);
    for k in 0..12 {
        level.noise(3.0 + k as f32 * 0.1, 8.0, None);
    }
    let mut heard = Vec::new();
    let mut ticks = 0;
    while !level.noises.is_empty() {
        let before = level.rays.get();
        heard.extend(
            level
                .tick()
                .into_iter()
                .map(|(id, u)| (u.info.position.x, id)),
        );
        // The last perceiver asked ends past it.
        assert!(level.rays.get() - before < RAYS + 100);
        ticks += 1;
        assert!(ticks < 20);
    }
    assert!(ticks > 1, "one tick did it all");
    assert_eq!(heard.len(), 12 * 64);
    heard.sort_by_key(|h| h.1);
    let in_order = |of: &[(f32, u32)]| of.len() == 12 && of.is_sorted();
    assert!(heard.chunk_by(|a, b| a.1 == b.1).all(in_order));
}

#[test]
fn a_tick_stops_at_its_searching_and_goes_on_from_there() {
    let mut level = Level::new(2);
    let mut paths = (*rooms(2)).clone();
    let zone = &mut paths.zones[0];
    zone.points.extend((0..1000).map(|k| Point {
        at: Vec3::new(
            1.0 + (k % 40) as f32 * 0.2,
            1.0,
            1.0 + (k / 40) as f32 * 0.3,
        ),
        gate: None,
    }));
    let n = zone.points.len() as u32;
    let pairs = (0..n).flat_map(|a| (a + 1..n).map(move |b| (a, b)));
    zone.links = pairs.filter_map(|(a, b)| zone.link(a, b)).collect();
    level.scene.sound_paths = Some(Arc::new(paths));
    level.follow();
    level.bot(15.0, 5.0, Paths, 60.0);
    for k in 0..12 {
        level.noise(3.0 + k as f32 * 0.1, 8.0, None);
    }
    let mut heard = Vec::new();
    for _ in 0..8 {
        heard.push(level.tick().len());
        assert!(level.rays.take() < RAYS, "the searching stops it");
    }
    assert!(
        heard[0] < 12 && heard.iter().sum::<usize>() == 12,
        "{heard:?}"
    );
}

#[test]
fn a_flood_of_noises_is_bounded_and_told_once() {
    rusty_test_support::logs::init();
    rusty_test_support::logs::take();
    let mut level = Level::new(1);
    level.bot(1.0, 5.0, Paths, 30.0);
    for _ in 0..WAITING + 50 {
        level.noise(5.0, 8.0, None);
    }
    assert_eq!(level.tick().len(), WAITING);
    let told = rusty_test_support::logs::take();
    assert_eq!(told.iter().filter(|l| l.contains("wait")).count(), 1);
}

#[test]
fn a_level_with_no_bake_hears_by_radius_and_says_so_once() {
    rusty_test_support::logs::init();
    rusty_test_support::logs::take();
    let mut level = Level::new(2);
    level.scene.sound_paths = None;
    level.follow();
    level.bot(15.0, 5.0, Paths, 11.0);
    assert_eq!(
        (level.noise(5.0, 8.0, None), level.noise(5.0, 8.0, None)),
        (1, 1)
    );
    assert!(level.noises.is_empty());
    let told = rusty_test_support::logs::take();
    assert_eq!(told.iter().filter(|l| l.contains("BakePaths")).count(), 1);
}
