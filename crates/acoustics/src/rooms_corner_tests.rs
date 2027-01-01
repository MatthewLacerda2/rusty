use glam::Vec3;

use crate::{Face, Opening};

fn face(min: [f32; 3], max: [f32; 3], way: Vec3) -> Face {
    Face {
        min: min.into(),
        max: max.into(),
        way,
    }
}

/// Zone 0 in the corner 8 m a side, zone 1 round it past its sides at x and z of 8.
fn corner() -> Opening {
    Opening {
        zones: [0, 1],
        width: 4.0,
        faces: vec![
            face([8.0, 0.0, 0.0], [8.0, 3.0, 8.0], Vec3::X),
            face([0.0, 0.0, 8.0], [8.0, 3.0, 8.0], Vec3::Z),
        ],
        spots: Vec::new(),
    }
}

fn at(x: f32, z: f32) -> Vec3 {
    Vec3::new(x, 1.5, z)
}

#[test]
fn the_side_is_right_at_every_face_and_at_the_corner_between() {
    let o = corner();
    for (x, z, want) in [
        (7.9, 4.0, 0),
        (8.1, 4.0, 1),
        (4.0, 7.9, 0),
        (4.0, 8.1, 1),
        (7.0, 7.0, 0),
        (9.0, 9.0, 1),
        (9.0, 7.9, 1),
        (7.9, 9.0, 1),
        (1.0, 1.0, 0),
    ] {
        assert_eq!(o.side(at(x, z)), want, "at {x} {z}");
    }
}

#[test]
fn the_blend_follows_the_faces_not_the_box_round_them() {
    let o = corner();
    assert_eq!(o.passes(at(2.0, 2.0)), 0.0);
    assert_eq!(o.passes(at(8.0, 2.0)), 1.0);
    assert_eq!(o.passes(at(2.0, 8.0)), 1.0);
    assert!(o.parts(at(4.0, 4.0), at(4.0, 9.0), 0.25));
    assert!(!o.parts(at(1.0, 1.0), at(6.0, 6.0), 0.25));
}

#[test]
fn a_slanted_mouth_answers_by_all_its_faces_together() {
    // A plane from (4, 0) to (0, 2): twice as much of it faces z as x.
    let o = Opening {
        faces: vec![
            face([0.0, 0.0, 0.0], [4.0, 3.0, 2.0], Vec3::X * 8.0),
            face([0.0, 0.0, 0.0], [4.0, 3.0, 2.0], Vec3::Z * 16.0),
        ],
        ..corner()
    };
    assert_eq!(o.side(at(3.0, 0.2)), 0);
    assert_eq!(o.side(at(3.5, 0.5)), 1);
    assert_eq!(o.side(at(0.5, 1.5)), 0);
}

#[test]
fn each_face_blends_over_its_own_width_and_one_alone_over_the_openings() {
    let mut o = Opening {
        width: 20.0,
        ..corner()
    };
    assert_eq!(o.passes(at(4.0, 4.0)), 0.0);
    assert!(o.passes(at(5.0, 4.0)) > 0.0);
    o.faces.truncate(1);
    assert!(o.passes(at(4.0, 4.0)) > 0.0);
}
