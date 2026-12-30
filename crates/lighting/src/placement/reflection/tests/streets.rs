use std::f32::consts::PI;

use super::*;

#[test]
fn a_street_grid_gets_a_fitted_box_a_street_and_a_crossing() {
    let placed = place(&six_levels::streets(0.0));
    assert_eq!(placed.fitted().count(), 16, "12 streets, 4 crossings");
    assert!(placed.fitted().all(|p| p.rotation == Quat::IDENTITY));
    // Between two towers, 12 m apart.
    let held = placed.holding(Vec3::new(0.0, 1.5, 15.0));
    let street = held.first().expect("a street's box");
    let (lo, hi) = (street.box_min, street.box_max);
    assert!((lo.z - 9.0).abs() < 1e-3 && (hi.z - 21.0).abs() < 1e-3);
    assert_eq!(lo.y, 0.0, "on the ground");
}

#[test]
fn a_grid_turned_30_degrees_gets_the_same_boxes_turned() {
    let turn = PI / 6.0;
    let placed = place(&six_levels::streets(turn));
    assert_eq!(placed.fitted().count(), 16);
    for p in placed.fitted() {
        // The walls' way, a quarter turn being the same box.
        assert!((yaw(p) - 30.0).abs() < 0.1, "{}: {p:?}", yaw(p));
    }
    let middle = Quat::from_rotation_y(turn) * Vec3::new(0.0, 1.5, 15.0);
    let held = placed.holding(middle);
    let size = held.first().map(|p| p.box_max - p.box_min).expect("a box");
    assert!(
        (size.x.min(size.z) - 12.0).abs() < 1e-2,
        "wall to wall: {size}"
    );
}
