use glam::Vec3;

use super::{bake, by_hand, level, paths, rooms, shell, walled, zone_at};

#[test]
fn two_rooms_and_a_door_are_two_zones_and_one_opening() {
    let door = rooms(&[([0.0, 0.0], [4.0, 4.0]), ([0.0, 5.0], [4.0, 10.0])]);
    let p = paths(&door);
    assert_eq!((walled(&p), p.openings.len()), (2, 1));
    let o = &p.openings[0];
    assert_eq!(o.spots.len(), 1);
    assert!(
        o.spots[0].distance(Vec3::new(10.25, 2.0, 4.5)) < 0.6,
        "{o:?}"
    );
    assert!((o.width - 1.0).abs() <= 0.25, "{o:?}");
    // The door sees each whole room but the corners beside it.
    let points = |z: &u32| p.zones[*z as usize].points.len();
    assert!(o.zones.iter().map(points).max() <= Some(4), "{:?}", p.zones);
}

#[test]
fn a_corner_or_a_pillar_in_a_room_splits_nothing() {
    let mut bent = shell([15.0, 3.0, 15.0]);
    bent.push(([4.0, 0.0, 4.0], [15.0, 3.0, 15.0]));
    let p = paths(&bent);
    assert_eq!((walled(&p), p.openings.len()), (1, 0));
    let mut pillar = shell([10.0, 4.0, 10.0]);
    pillar.push(([4.5, 0.0, 4.5], [5.5, 4.0, 5.5]));
    let p = paths(&pillar);
    assert_eq!((walled(&p), p.openings.len()), (1, 0));
    let inside = p.zones.iter().find(|z| !z.open).expect("the room");
    assert!(inside.links.len() >= 2, "round it: {inside:?}");
}

#[test]
fn a_window_is_an_opening_and_a_crack_is_not() {
    let window = [
        ([0.0, 0.0], [4.0, 4.0]),
        ([0.0, 5.0], [4.0, 10.0]),
        ([0.0, 4.0], [1.0, 5.0]),
        ([2.0, 4.0], [4.0, 5.0]),
    ];
    let p = paths(&rooms(&window));
    assert_eq!((walled(&p), p.openings.len()), (2, 1));
    let at = p.openings[0].spots[0];
    assert!(at.distance(Vec3::new(10.25, 1.5, 4.5)) < 0.5, "{at}");
    for from in [4.0, 4.1, 4.22] {
        let crack = [([0.0, 0.0], [4.0, from]), ([0.0, from + 0.05], [4.0, 10.0])];
        let p = paths(&rooms(&crack));
        assert_eq!((walled(&p), p.openings.len()), (2, 0), "at {from}");
    }
}

#[test]
fn two_storeys_join_only_at_the_stairs() {
    let mut all = shell([16.0, 7.0, 8.0]);
    // The floor between them, with a well at one end.
    all.push(([0.0, 3.0, 0.0], [10.0, 3.5, 8.0]));
    all.push(([10.0, 3.0, 2.0], [16.0, 3.5, 8.0]));
    all.extend((0..14).map(|k| {
        let (x, y) = (15.0 - k as f32 * 0.35, 0.25 * (k + 1) as f32);
        ([x, 0.0, 0.0], [x + 0.35, y, 2.0])
    }));
    let p = paths(&all);
    let (low, high) = (Vec3::new(3.0, 1.5, 5.0), Vec3::new(3.0, 5.0, 5.0));
    let (low, high) = (zone_at(&p, low), zone_at(&p, high));
    assert_ne!(low, high, "{:?}", p.openings);
    let spots = p.openings.iter().flat_map(|o| &o.spots);
    for s in spots {
        assert!(
            s.x > 9.0 && s.z < 3.0,
            "an opening away from the stairs: {s}"
        );
    }
    assert!(!p.openings.is_empty());
}

#[test]
fn a_hand_placed_zone_wins() {
    let mut scene = level(&shell([20.0, 4.0, 10.0]));
    assert_eq!(walled(&bake(&scene).0), 1);
    by_hand(
        &mut scene,
        Vec3::new(15.0, 2.0, 5.0),
        Vec3::new(10.0, 4.0, 12.0),
    );
    let (p, _) = bake(&scene);
    assert_eq!((walled(&p), p.openings.len()), (2, 1));
    let hand = p.zones.iter().find(|z| z.by_hand).expect("by hand");
    assert!((hand.min.x - 10.0).abs() < 0.3 && (hand.max.x - 20.0).abs() < 0.3);
    // Ten metres of open side, crossed at more places than one.
    assert!(p.openings[0].spots.len() > 1, "{:?}", p.openings);
}

#[test]
fn air_too_low_to_stand_in_is_a_zone_only_where_it_joins_two() {
    // Two rooms with 4 m between them, and in it a crawl space 1.2 m high.
    let between = |ends: [f32; 2]| {
        let mut all = shell([24.0, 4.0, 6.0]);
        all.push(([10.0, 1.2, 0.0], [14.0, 4.0, 6.0]));
        let side = |x: f32| ([x, 0.0, 0.0], [x + 0.3, 1.2, 6.0]);
        all.extend(ends.into_iter().filter(|x| *x > 0.0).map(side));
        paths(&all)
    };
    let low = |p: &rusty_acoustics::SoundPaths| {
        let within = |z: &&rusty_acoustics::Zone| !z.open && z.max.y < 1.5;
        p.zones.iter().filter(within).count()
    };
    let through = between([0.0, 0.0]);
    assert_eq!(
        (walled(&through), low(&through)),
        (3, 1),
        "{:?}",
        through.openings
    );
    assert_eq!(through.openings.len(), 2);
    let dead_end = between([0.0, 13.7]);
    assert_eq!((walled(&dead_end), low(&dead_end)), (2, 0));
    let shut = between([10.0, 13.7]);
    assert_eq!((walled(&shut), low(&shut)), (2, 0));
}
