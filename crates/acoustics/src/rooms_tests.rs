use glam::Vec3;

use crate::{BakedFrom, Face, Gate, Opening, Point, SoundPaths, Zone};

/// Three rooms 10 m long in a row along x, 4 m wide and 3 m high, a 2 m door between each two.
fn row() -> SoundPaths {
    let door = |k: u32| Opening {
        zones: [k, k + 1],
        width: 2.0,
        faces: vec![Face {
            min: Vec3::new(10.0 * (k + 1) as f32, 0.0, 1.0),
            max: Vec3::new(10.0 * (k + 1) as f32, 3.0, 3.0),
            way: Vec3::X,
        }],
        spots: vec![Vec3::new(10.0 * (k + 1) as f32, 1.5, 2.0)],
    };
    let openings = vec![door(0), door(1)];
    let room = |k: u32| {
        let x = 10.0 * k as f32;
        let gate = |o: u32| Point {
            at: openings[o as usize].spots[0],
            gate: Some(Gate {
                opening: o,
                spot: 0,
            }),
        };
        let middle = Point {
            at: Vec3::new(x + 5.0, 1.5, 2.0),
            gate: None,
        };
        let gates = [k.checked_sub(1), (k < 2).then_some(k)];
        Zone {
            min: Vec3::new(x, 0.0, 0.0),
            max: Vec3::new(x + 10.0, 3.0, 4.0),
            points: gates
                .into_iter()
                .flatten()
                .map(gate)
                .chain([middle])
                .collect(),
            ..Zone::default()
        }
    };
    SoundPaths {
        from: BakedFrom {
            cell: 0.25,
            ..BakedFrom::default()
        },
        zones: (0..3).map(room).collect(),
        openings,
    }
}

fn head(x: f32, z: f32) -> Vec3 {
    Vec3::new(x, 1.7, z)
}

fn zone(paths: &SoundPaths, at: Vec3) -> Option<usize> {
    paths.place(at, |_| true).map(|p| p.zone)
}

#[test]
fn a_door_is_crossed_in_its_middle_and_its_point_belongs_to_the_side_one_stands_on() {
    let row = row();
    for (x, want) in [(2.0, 0), (9.9, 0), (10.1, 1), (15.0, 1), (19.9, 1)] {
        assert_eq!(zone(&row, head(x, 2.0)), Some(want), "at {x}");
    }
    assert_eq!(zone(&row, head(-3.0, 2.0)), None, "outside every box");
}

#[test]
fn a_point_seen_through_an_opening_tells_the_zone_on_this_side_of_it() {
    let mut row = row();
    // The boxes overlap, and only the far room's middle is seen.
    row.zones[1].min.x = 0.0;
    let middle = row.zones[1].points[2].at;
    let place = row.place(head(7.0, 2.0), |p| p == middle).expect("seen");
    assert_eq!(place.zone, 0);
    assert!((place.far - head(7.0, 2.0).distance(middle)).abs() < 1e-5);
}

#[test]
fn the_nearest_point_seen_decides_and_a_place_that_sees_none_is_in_no_zone() {
    let mut row = row();
    row.zones[2] = Zone {
        points: vec![Point {
            at: head(4.0, 2.0),
            gate: None,
        }],
        ..row.zones[0].clone()
    };
    row.openings.clear();
    row.zones[0].points.retain(|p| p.gate.is_none());
    assert_eq!(zone(&row, head(3.0, 2.0)), Some(2), "nearer");
    let near = row.zones[2].points[0].at;
    let seen = row.place(head(3.0, 2.0), |p| p != near);
    assert_eq!(seen.map(|p| p.zone), Some(0), "behind a wall");
    let mut looks = 0;
    row.zones[0].points = (0..500)
        .map(|k| Point {
            at: head(k as f32 * 0.01, 1.0),
            gate: None,
        })
        .collect();
    let none = row.place(head(3.0, 2.0), |_| {
        looks += 1;
        false
    });
    assert_eq!(none, None);
    assert_eq!(looks, 64, "it gives up");
}

#[test]
fn the_zones_either_side_of_a_door_glide_into_each_other() {
    let row = row();
    let second = |x: f32| {
        let at = head(x, 2.0);
        let shares = row.shares(at, usize::from(x > 10.0));
        assert!((shares.iter().map(|s| s.1).sum::<f32>() - 1.0).abs() < 1e-6);
        shares.iter().find(|s| s.0 == 1).map_or(0.0, |s| s.1)
    };
    assert_eq!((second(5.0), second(8.9)), (0.0, 0.0));
    assert!((second(9.5) - 0.25).abs() < 1e-5, "{}", second(9.5));
    assert_eq!(second(10.0), 0.5);
    assert!((second(10.5) - 0.75).abs() < 1e-5);
    assert_eq!(second(11.1), 1.0);
    let steps = (0..400).map(|k| second(8.0 + k as f32 * 0.01));
    steps.fold(0.0, |was, now| {
        assert!(now >= was && now - was < 0.006, "{was} to {now}");
        now
    });
}

#[test]
fn a_second_door_close_by_makes_no_step_either() {
    let mut row = row();
    // The middle room is a lobby 0.6 m deep.
    let door = &mut row.openings[1].faces[0];
    let to = door.min.x - 10.6;
    door.min.x -= to;
    door.max.x -= to;
    let last = |x: f32, zone: usize| {
        let shares = row.shares(head(x, 2.0), zone);
        shares.iter().find(|s| s.0 == 2).map_or(0.0, |s| s.1)
    };
    let (before, after) = (last(9.999, 0), last(10.001, 1));
    assert!(before > 0.1, "heard through both: {before}");
    assert!((before - after).abs() < 0.005, "{before} then {after}");
}
