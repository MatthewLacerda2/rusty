use glam::Vec3;

use super::{block, find, room, solids, two_rooms, walled, Cut, Spaces, CELL};
use crate::placement::six_levels::shooter;
use crate::placement::Solid;

#[test]
fn a_level_of_nothing_has_no_spaces_and_a_lone_block_only_open_air() {
    assert!(Spaces::find(&[], CELL).is_none());
    let lone = find(&[block([0.0, 0.0, 0.0], [1.0, 1.0, 1.0])]);
    assert_eq!(walled(&lone), []);
    assert!(lone.spaces.iter().all(|s| s.open));
    assert!(lone.at(Vec3::new(0.5, 4.5, 0.5)).is_some(), "over its top");
}

#[test]
fn a_sealed_room_is_a_space_with_no_opening() {
    let s = find(&room([0.0, 0.0, 0.0], [5.0, 3.0, 4.0]));
    let inside = walled(&s);
    assert_eq!(inside.len(), 1);
    assert!((inside[0].volume - 60.0).abs() < 6.0, "{inside:?}");
    let k = s.at(Vec3::new(2.5, 1.0, 2.0)).expect("inside");
    assert!(s.openings.iter().all(|o| !o.spaces.contains(&k)));
    assert_eq!(
        s.cells().filter(|c| c.1 == k).count() as f32 * CELL.powi(3),
        inside[0].volume
    );
}

#[test]
fn a_crack_the_grid_cannot_measure_is_no_space() {
    let s = find(&[
        block([0.0, 0.0, 0.0], [10.0, 1.0, 10.0]),
        block([0.0, 1.25, 0.0], [10.0, 2.0, 10.0]),
    ]);
    assert_eq!(walled(&s), []);
}

#[test]
fn broken_corners_are_left_out() {
    let mut all = room([0.0, 0.0, 0.0], [5.0, 3.0, 4.0]);
    all.push(Solid {
        vertices: vec![Vec3::ZERO, Vec3::NAN, Vec3::X, Vec3::Y],
        triangles: vec![[0, 1, 2], [0, 2, 9], [0, 2, 3]],
        convex: false,
        collider: true,
    });
    assert_eq!(walled(&find(&all)).len(), 1);
    let far = Solid::cuboid(Vec3::splat(-3.0e38), Vec3::splat(3.0e38));
    assert!(Spaces::find(&[far], CELL).is_none());
}

#[test]
fn a_level_too_large_for_its_cell_is_gridded_coarser() {
    let level = two_rooms(&[(0.0, 4.0), (6.0, 10.0)]);
    let s = Spaces::capped(&level, &Cut::of(0.1), 100_000).expect("two rooms");
    assert!(s.cell() > 0.1 && s.label.len() <= 100_000, "{}", s.cell());
    assert_eq!(walled(&s).len(), 2);
    let wide = [block([-1.0e6, 0.0, -1.0e6], [1.0e6, 1.0, 1.0e6])];
    let s = Spaces::capped(&wide, &Cut::of(CELL), 100_000).expect("a plain");
    assert!(s.label.len() <= 100_000);
}

#[test]
fn a_mast_and_a_long_road_cost_no_more_than_their_air() {
    let mast = [
        block([0.0, 0.0, 0.0], [90.0, 1.0, 90.0]),
        block([0.0, 0.0, 0.0], [1.0, 1.0e9, 1.0]),
    ];
    let mast = Spaces::capped(&mast, &Cut::of(CELL), 5_000_000).expect("a mast");
    assert!(mast.cell() > CELL && mast.label.len() <= 5_000_000);
    let road = Spaces::find(&[block([0.0, 0.0, 0.0], [4000.0, 0.3, 1.0])], CELL).expect("a road");
    let over = |k: i32| road.at(Vec3::new(1000.0 + k as f32 * CELL, 1.0, 0.5));
    assert!((0..200).all(|k| over(k).is_some()), "no gap in it");
}

#[test]
fn the_same_level_gives_the_same_spaces_in_the_same_order() {
    let level = solids(&shooter());
    let (a, b) = (find(&level), find(&level));
    assert_eq!((&a.spaces, &a.openings), (&b.spaces, &b.openings));
    assert!(a.cells().eq(b.cells()));
}
