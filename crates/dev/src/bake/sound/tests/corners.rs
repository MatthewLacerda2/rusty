use glam::Vec3;

use super::{bake, by_hand, level, paths, shell};
use rusty_acoustics::SoundPaths;

/// The part of `zone` heard at a place, as the listener finds it: from the nearest point of all.
fn part(paths: &SoundPaths, zone: usize, at: [f32; 2]) -> f32 {
    heard(paths, zone, at, |_, _| true)
}

fn heard(paths: &SoundPaths, zone: usize, [x, z]: [f32; 2], sees: fn(Vec3, Vec3) -> bool) -> f32 {
    let at = Vec3::new(x, 1.7, z);
    let place = paths.place(at, |p| sees(at, p)).expect("in a zone");
    let shares = paths.shares(at, place.zone);
    shares.iter().find(|s| s.0 == zone).map_or(0.0, |s| s.1)
}

/// Not through the balcony's floor, 3 m to 3.5 m up over the corner.
fn clear(a: Vec3, b: Vec3) -> bool {
    (0..=100).all(|k| {
        let p = a.lerp(b, k as f32 / 100.0);
        p.y < 3.0 || p.y > 3.5 || p.x > 8.0 || p.z > 8.0
    })
}

#[test]
fn under_a_balcony_open_on_two_sides_its_own_ring_is_at_the_back() {
    // A hall 24 m a side, and in a corner 8 m a side under a floor 3 m up.
    let mut all = shell([24.0, 10.0, 24.0]);
    all.push(([0.0, 3.0, 0.0], [8.0, 3.5, 8.0]));
    let mut scene = level(&all);
    by_hand(
        &mut scene,
        Vec3::new(4.0, 1.5, 4.0),
        Vec3::new(8.0, 3.0, 8.0),
    );
    let p = bake(&scene).0;
    let under = p.zones.iter().position(|z| z.by_hand).expect("by hand");
    let o = &p.openings;
    assert_eq!(o.len(), 1, "one mouth round the corner: {o:?}");
    assert_eq!(o[0].faces.len(), 2, "{o:?}");
    eprintln!(
        "{o:?} {:?}",
        p.zones
            .iter()
            .map(|z| (z.by_hand, z.min, z.max))
            .collect::<Vec<_>>()
    );
    let own = |at| heard(&p, under, at, clear);
    for back in [[0.5, 0.5], [2.0, 1.0], [1.0, 2.0]] {
        assert_eq!(own(back), 1.0, "at the back {back:?}");
    }
    for mouth in [[8.0, 4.0], [4.0, 8.0]] {
        let half = own(mouth);
        assert!((half - 0.5).abs() < 0.05, "at {mouth:?}: {half}");
    }
    for past in [[14.0, 4.0], [4.0, 14.0], [14.0, 14.0]] {
        assert_eq!(own(past), 0.0, "past the mouths {past:?}");
    }
}

#[test]
fn a_zone_open_all_round_is_itself_in_the_middle_and_the_room_outside() {
    let mut scene = level(&shell([30.0, 8.0, 30.0]));
    by_hand(
        &mut scene,
        Vec3::new(15.0, 4.0, 15.0),
        Vec3::new(10.0, 8.0, 10.0),
    );
    let p = bake(&scene).0;
    assert_eq!(p.openings.len(), 1, "{:?}", p.openings);
    let middle = p.zones.iter().position(|z| z.by_hand).expect("by hand");
    assert_eq!(part(&p, middle, [15.0, 15.0]), 1.0);
    for way in [[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0], [1.0, 1.0]] {
        let at = |far: f32| way.map(|w: f32| 15.0 + w * far);
        assert_eq!(part(&p, middle, at(13.0)), 0.0, "outside, {way:?}");
        assert!(part(&p, middle, at(4.5)) > 0.5, "within, {way:?}");
        assert!(part(&p, middle, at(5.5)) < 0.5, "past, {way:?}");
    }
}

#[test]
fn a_zone_open_on_one_side_keeps_one_face() {
    let p = paths(&super::rooms(&[
        ([0.0, 0.0], [4.0, 4.0]),
        ([0.0, 6.0], [4.0, 10.0]),
    ]));
    assert_eq!(p.openings[0].faces.len(), 1);
}
