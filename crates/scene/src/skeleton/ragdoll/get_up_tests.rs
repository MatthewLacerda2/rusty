use glam::{Quat, Vec3};

use super::yaw_between;

#[test]
fn yaw_between_is_the_turn_about_up_that_takes_one_direction_onto_the_other() {
    for angle in [0.0f32, 0.7, -2.0, 3.0] {
        let from = Vec3::new(0.3, 0.5, 1.0);
        let to = Quat::from_rotation_y(angle) * from + Vec3::Y;
        let turn = yaw_between(from, to);
        let back = Quat::from_rotation_y(turn) * Vec3::new(from.x, 0.0, from.z);
        assert!(
            back.abs_diff_eq(Vec3::new(to.x, 0.0, to.z), 1e-5),
            "{angle}: {turn}"
        );
    }
    assert_eq!(
        yaw_between(Vec3::Y, Vec3::X),
        0.0,
        "a vertical direction has no yaw"
    );
}
