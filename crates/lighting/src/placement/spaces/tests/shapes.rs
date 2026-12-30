use glam::Vec3;

use super::{block, doors, find, room, two_rooms, walled};

const ROOM: ([f32; 3], [f32; 3]) = ([0.0, 0.0, 0.0], [10.0, 4.0, 10.0]);

#[test]
fn what_stands_or_hangs_in_a_room_makes_no_second_space() {
    for (what, solid) in [
        ("nothing", block([4.0, -0.4, 4.0], [5.0, -0.2, 5.0])),
        ("a pillar", block([4.5, 0.0, 4.5], [5.5, 4.0, 5.5])),
        ("a crate", block([6.0, 0.0, 6.5], [7.5, 1.5, 8.0])),
        ("a tall crate", block([7.0, 0.0, 5.0], [8.5, 2.0, 6.5])),
        ("a low beam", block([4.8, 3.2, 0.0], [5.2, 4.0, 10.0])),
        ("half a wall", block([4.8, 0.0, 0.0], [5.2, 4.0, 3.0])),
    ] {
        let mut all = room(ROOM.0, ROOM.1);
        all.push(solid);
        let s = find(&all);
        assert_eq!(walled(&s).len(), 1, "{what}: {:?}", walled(&s));
    }
}

#[test]
fn a_wide_plain_room_is_one_space_and_so_is_a_bent_corridor() {
    let plain = find(&room([0.0, 0.0, 0.0], [40.0, 3.0, 25.0]));
    assert_eq!(walled(&plain).len(), 1);
    let mut bent = room([0.0, 0.0, 0.0], [15.0, 3.0, 15.0]);
    bent.push(block([2.0, 0.0, 2.0], [15.0, 3.0, 15.0]));
    assert_eq!(walled(&find(&bent)).len(), 1);
}

#[test]
fn a_wide_arch_between_two_halls_parts_them() {
    // As high as the halls, so only its width tells it.
    let s = find(&two_rooms(&[(0.0, 3.0), (7.0, 10.0)]));
    assert_eq!(walled(&s).len(), 2, "{:?}", walled(&s));
    let arch = doors(&s);
    assert_eq!(arch.len(), 1, "{arch:?}");
    assert!((arch[0].width - 4.0).abs() <= 0.5, "{arch:?}");
    assert!(arch[0].middle.distance(Vec3::new(10.25, 2.0, 5.0)) < 0.6);
}

#[test]
fn two_doors_between_the_same_rooms_are_two_openings() {
    let s = find(&two_rooms(&[(0.0, 1.0), (2.0, 7.0), (8.5, 10.0)]));
    let found = doors(&s);
    assert_eq!((walled(&s).len(), found.len()), (2, 2), "{found:?}");
    assert_eq!(found[0].spaces, found[1].spaces);
    for (door, middle, width) in [(found[0], 1.5, 1.0), (found[1], 7.75, 1.5)] {
        assert!((door.middle.z - middle).abs() <= 0.25, "{door:?}");
        assert!((door.width - width).abs() <= 0.5, "{door:?}");
    }
}

#[test]
fn a_part_of_a_cell_changes_no_count() {
    for k in 0..5 {
        let by = Vec3::new(0.053, 0.031, 0.047) * k as f32;
        let mut all = two_rooms(&[(0.0, 4.0), (5.2, 10.0)]);
        all.push(block([3.0, 0.0, 3.0], [4.5, 1.5, 4.5]));
        for v in all.iter_mut().flat_map(|s| &mut s.vertices) {
            *v += by;
        }
        // Holds the grid where it is.
        all.push(block([-9.0, -9.0, -9.0], [-8.5, -8.5, -8.5]));
        let s = find(&all);
        assert_eq!((walled(&s).len(), doors(&s).len()), (2, 1), "{by}");
    }
}
