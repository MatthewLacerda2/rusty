use glam::{Quat, Vec3};

use super::super::{fitting, space::describe, MOST};
use super::{block, doors, find, room, two_rooms, walled, CELL};

#[test]
fn a_width_is_metres_between_the_walls_however_low_the_roof() {
    let s = walled(&find(&room([0.0, 0.0, 0.0], [40.0, 3.0, 25.0])));
    assert!((s[0].width - 25.0).abs() <= 2.0 * CELL, "{s:?}");
    let off = s[0].widest.distance(Vec3::new(20.0, 1.5, 12.5));
    assert!(off <= 2.0 * CELL, "not its middle: {s:?}");
}

#[test]
fn a_corridors_widest_place_is_half_way_along_it_turned_or_not() {
    let middle = Vec3::new(15.0, 1.5, 1.5);
    for turn in [0.0, 0.1, 0.4] {
        let turn = Quat::from_rotation_y(turn);
        let mut all = room([0.0, 0.0, 0.0], [30.0, 3.0, 3.0]);
        for v in all.iter_mut().flat_map(|s| &mut s.vertices) {
            *v = turn * *v;
        }
        let s = walled(&find(&all));
        assert_eq!(s.len(), 1);
        assert!((s[0].width - 3.0).abs() <= 2.0 * CELL, "{s:?}");
        let off = s[0].widest.distance(turn * middle);
        assert!(off <= 2.0 * CELL, "{off} m off: {s:?}");
    }
}

#[test]
fn of_two_places_as_wide_the_widest_is_the_middle_of_the_larger() {
    // A wide room, its walls drawn in for a while.
    let mut all = room([0.0, 0.0, 0.0], [40.0, 4.0, 10.0]);
    all.push(block([10.0, 0.0, 0.0], [16.0, 4.0, 1.0]));
    let s = walled(&find(&all));
    assert_eq!(s.len(), 1, "{s:?}");
    let off = s[0].widest.distance(Vec3::new(28.0, 2.0, 5.0));
    assert!(off <= 2.0, "{off} m off: {s:?}");
}

#[test]
fn a_low_wide_opening_is_as_wide_as_it_is() {
    let mut all = two_rooms(&[(0.0, 2.0), (8.0, 10.0)]);
    all.push(block([10.0, 1.0, 2.0], [10.5, 4.0, 8.0]));
    let s = find(&all);
    let slot = doors(&s);
    assert_eq!((walled(&s).len(), slot.len()), (2, 1), "{slot:?}");
    assert!((slot[0].width - 6.0).abs() <= 2.0 * CELL, "{slot:?}");
}

#[test]
fn a_space_of_more_cells_than_an_f32_counts_has_its_whole_volume() {
    let inside = room([0.0, 0.0, 0.0], [16.0, 9.0, 16.0]);
    let air = fitting(&inside, 0.05, MOST).expect("a room");
    let mut label = vec![0; air.cells()];
    let s = describe(&air, &mut label, u32::MAX);
    assert!(label.len() > 1 << 24, "{}", label.len());
    let whole = label.len() as f32 * air.columns.frame.cell.powi(3);
    assert!((s[0].volume / whole - 1.0).abs() < 1.0e-3, "{s:?} {whole}");
}
