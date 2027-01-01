use glam::{Mat4, Quat, Vec3};

use super::{block, doors, find, room, two_rooms, walled, Cut, Spaces, Volume, CELL};

fn cut(solids: &[crate::placement::Solid], cut: Cut) -> Spaces {
    Spaces::cut(solids, &cut).expect("something solid")
}

#[test]
fn an_opening_under_the_least_width_joins_nothing() {
    let level = two_rooms(&[(0.0, 4.0), (5.0, 10.0)]);
    let least = |least_opening: f32| Cut {
        least_opening,
        ..Cut::of(CELL)
    };
    assert_eq!(doors(&cut(&level, least(0.75))).len(), 1, "a 1 m door");
    let shut = cut(&level, least(1.5));
    assert_eq!((walled(&shut).len(), doors(&shut).len()), (2, 0));
}

#[test]
fn a_space_too_small_joins_the_neighbour_it_opens_to_most() {
    // A closet of 2 x 4 x 2 m behind a 1 m door, off the second room.
    let mut level = two_rooms(&[(0.0, 4.0), (6.0, 10.0)]);
    level.push(block([18.0, 0.0, 7.5], [20.5, 4.0, 8.0]));
    level.push(block([18.0, 0.0, 8.0], [18.5, 4.0, 8.5]));
    level.push(block([18.0, 0.0, 9.5], [18.5, 4.0, 10.0]));
    let least = |least_space: f32| Cut {
        least_space,
        ..Cut::of(CELL)
    };
    let all = cut(&level, least(4.0));
    assert_eq!(walled(&all).len(), 3, "{:?}", walled(&all));
    let two = cut(&level, least(40.0));
    assert_eq!((walled(&two).len(), doors(&two).len()), (2, 1));
    let at = |x: f32, z: f32| two.at(Vec3::new(x, 1.0, z));
    assert!(at(19.5, 9.0).is_some());
    assert_eq!(at(19.5, 9.0), at(15.0, 5.0), "the room it opens to");
}

#[test]
fn a_box_makes_its_air_one_space_and_the_smaller_of_two_wins() {
    let level = room([0.0, 0.0, 0.0], [20.0, 4.0, 10.0]);
    let volume = |at: [f32; 3], size: [f32; 3]| {
        let turn = Quat::from_rotation_y(std::f32::consts::PI);
        Volume::new(Mat4::from_scale_rotation_translation(
            Vec3::from(size),
            turn,
            Vec3::from(at),
        ))
    };
    let half = volume([15.0, 2.0, 5.0], [10.0, 6.0, 12.0]).expect("a box");
    let corner = volume([19.0, 2.0, 9.0], [4.0, 6.0, 4.0]).expect("a box");
    let by_hand = [half, corner];
    let s = cut(
        &level,
        Cut {
            by_hand: &by_hand,
            ..Cut::of(CELL)
        },
    );
    let hand = |x: f32, z: f32| {
        let at = s.at(Vec3::new(x, 2.0, z)).expect("in the room");
        s.spaces[at].by_hand
    };
    assert_eq!(
        (hand(5.0, 5.0), hand(12.0, 5.0), hand(19.0, 9.0)),
        (None, Some(0), Some(1))
    );
    let mouth = s.openings.iter().find(|o| (o.width - 10.0).abs() < 0.5);
    assert!(mouth.is_some(), "the cut face: {:?}", s.openings);
    assert_eq!(volume([0.0; 3], [1.0, 0.0, 1.0]), None, "no inside");
}

#[test]
fn a_line_is_seen_along_through_one_space_only() {
    let mut level = two_rooms(&[(0.0, 4.0), (6.0, 10.0)]);
    level.push(block([4.0, 0.0, 4.0], [6.0, 4.0, 6.0]));
    let s = find(&level);
    let cell = |x: f32, z: f32| s.cell_at(Vec3::new(x, 1.1, z)).expect("in the air");
    let sees = |a: (f32, f32), b: (f32, f32)| {
        let (a, b) = (cell(a.0, a.1), cell(b.0, b.1));
        assert_eq!(s.sees(a, b), s.sees(b, a), "both ways");
        s.sees(a, b)
    };
    assert!(sees((1.0, 1.0), (9.0, 1.0)) && sees((1.0, 1.0), (3.0, 9.0)));
    assert!(!sees((1.0, 1.0), (9.0, 9.0)), "a pillar in the way");
    assert!(!sees((9.0, 5.0), (12.0, 5.0)), "through the door");
    let [lo, hi] = s.clear_box(cell(1.0, 1.0));
    let size = [0, 1, 2].map(|a| (hi[a] - lo[a] + 1) as f32 * CELL);
    assert_eq!(size[1], 4.0, "floor to roof");
    assert!(
        (size[0] * size[2] - 40.0).abs() < 5.0,
        "beside the pillar: {size:?}"
    );
    let open = s.openings.iter().position(|o| (o.width - 2.0).abs() < 0.3);
    let faces: Vec<[usize; 2]> = s.faces(open.expect("a door")).collect();
    assert!(faces.len() > 50, "{}", faces.len());
    let apart = |f: &[usize; 2]| s.space_of(f[0]) != s.space_of(f[1]);
    assert!(faces.iter().all(apart));
}
