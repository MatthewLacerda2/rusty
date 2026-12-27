use glam::Vec3;

use super::*;

#[test]
fn the_fan_is_level_and_spread_across_the_line_of_sight() {
    let source = Vec3::new(0.0, 0.0, 10.0);
    let [mid, a, b] = ray_targets(Vec3::ZERO, source, |_, _| None);
    assert_eq!(mid, Vec3::new(0.0, 0.0, 10.0 - SURFACE_CLEARANCE));
    assert_eq!((a.y, b.y), (0.0, 0.0), "level with the source");
    assert!((a.x.abs() - SOURCE_SPREAD).abs() < 1e-6 && a.x == -b.x);
}

#[test]
fn a_side_stops_short_of_what_is_beside_the_source() {
    let source = Vec3::new(0.0, 0.0, 10.0);
    // Something 0.2 m to the +X side of the source, nothing to the other.
    let hit = |from: Vec3, to: Vec3| (to.x > from.x + 0.2).then_some(0.2);
    let [mid, pulled, open] = ray_targets(Vec3::ZERO, source, hit);
    assert!((open.x - mid.x + SOURCE_SPREAD).abs() < 1e-6, "{open}");
    let reach = 0.2 - SURFACE_CLEARANCE;
    assert!((pulled.x - mid.x - reach).abs() < 1e-6, "{pulled}");
}

#[test]
fn the_fan_is_never_wider_than_the_source_is_far() {
    let source = Vec3::new(0.0, 0.0, 0.1);
    let [mid, a, b] = ray_targets(Vec3::ZERO, source, |_, _| None);
    assert!((mid.distance(a) - 0.1).abs() < 1e-6, "{a}");
    assert!((mid.distance(b) - 0.1).abs() < 1e-6, "{b}");
}
