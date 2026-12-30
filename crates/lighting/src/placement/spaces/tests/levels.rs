use glam::Vec3;

use super::{doors, find, solids, walled, Spaces};
use crate::placement::six_levels::{curve, flown, shooter, tiers};

#[test]
fn the_shooters_rooms_are_joined_by_its_three_doors() {
    let s = find(&solids(&shooter()));
    assert_eq!(walled(&s).len(), 4, "{:?}", s.spaces);
    let at = |x: f32, z: f32| s.at(Vec3::new(x, 1.6, z)).expect("in a room");
    let (west, east, corridor, north) = (at(2.0, 6.0), at(20.0, 6.0), at(2.0, 10.0), at(2.0, 14.0));
    let pair = |a: usize, b: usize| [a.min(b), a.max(b)];
    let found = doors(&s);
    for (door, spaces) in [
        (Vec3::new(7.0, 2.0, 7.85), pair(west, corridor)),
        (Vec3::new(23.0, 2.0, 7.85), pair(east, corridor)),
        (Vec3::new(15.0, 2.0, 12.15), pair(north, corridor)),
    ] {
        let near = found.iter().find(|o| o.middle.distance(door) < 0.6);
        let near = near.unwrap_or_else(|| panic!("no door at {door}: {found:?}"));
        assert_eq!(near.spaces, spaces);
        assert!((near.width - 2.0).abs() <= 0.25, "{near:?}");
    }
    assert_eq!(found.len(), 3);
}

#[test]
fn each_tier_is_a_space_and_the_hall_is_one_from_floor_to_roof() {
    // A coarser cell, for time.
    let s = Spaces::find(&solids(&tiers()), 0.4).expect("a hall");
    let at = |p: Vec3| s.at(p).expect("in the air");
    let hall = at(Vec3::Y);
    for y in [4.0, 8.0, 12.0, 17.0] {
        assert_eq!(at(Vec3::Y * y), hall, "{y} m up");
    }
    let mut all = vec![hall];
    for y in [3.0, 9.0, 15.0] {
        let round = |k: usize| {
            let (sin, cos) = (k as f32 * std::f32::consts::FRAC_PI_6).sin_cos();
            at(Vec3::new(13.5 * cos, y, 13.5 * sin))
        };
        let tier = round(0);
        assert!((1..12).all(|k| round(k) == tier), "{y} m up");
        assert!(!all.contains(&tier), "{y} m up");
        all.push(tier);
    }
    let rest = walled(&s).iter().filter(|s| s.volume > 10.0).count();
    assert_eq!(rest, all.len(), "{:?}", s.spaces);
}

#[test]
fn a_curved_corridor_is_one_space_and_so_is_a_tunnel_in_the_air() {
    assert_eq!(walled(&find(&solids(&curve()))).len(), 1);
    let flown = find(&solids(&flown()));
    let tunnel = walled(&flown);
    assert_eq!(tunnel.len(), 1, "{tunnel:?}");
    assert!((tunnel[0].volume - 30.0 * 6.0 * 8.0).abs() < 20.0);
}
