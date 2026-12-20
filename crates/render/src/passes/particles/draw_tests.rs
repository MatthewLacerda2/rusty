use super::*;
use glam::Vec3;
use rusty_scene::Camera;

/// The camera at `yaw` and `pitch`, rolled `roll` degrees.
fn camera_at(yaw: f32, pitch: f32, roll: f32) -> Camera {
    let mut cam = Camera::new(Vec3::ZERO, yaw, pitch);
    let f = cam.forward();
    let up0 = (Vec3::Y - f * f.y).normalize();
    let right0 = f.cross(up0);
    if roll != 0.0 {
        let (c, s) = (roll.to_radians().cos(), roll.to_radians().sin());
        // A positive roll leans `up` toward -right, as `roll_of_up` reads it.
        cam.up = up0 * c - right0 * s;
    }
    cam
}

/// The camera looking down -Z (yaw -90) and tilted `roll` degrees about its view axis.
fn camera(roll: f32) -> Camera {
    camera_at(-90.0, 20.0, roll)
}

/// The view matrix's right and up: `look_at`'s rows 0 and 1.
fn view_axes(cam: &Camera) -> (Vec3, Vec3) {
    let v = cam.view_matrix();
    (v.row(0).truncate(), v.row(1).truncate())
}

#[test]
fn an_unrolled_view_keeps_the_upright_basis() {
    let cam = camera(0.0);
    assert_eq!(cam.up, Vec3::Y);
    let f = cam.forward();
    let right = f.cross(Vec3::Y).normalize();
    assert_eq!(billboard_basis(&cam), (right, right.cross(f).normalize()));
}

#[test]
fn the_basis_is_the_view_matrix_axes_at_every_angle() {
    for (pitch, up) in [
        (-60.0_f32, Vec3::Y),
        (-84.0, Vec3::Y),
        (-89.0, Vec3::Y),
        // Pitch 90 with +Y up is a degenerate look-at, so this view uses Z.
        (90.0, Vec3::Z),
    ] {
        for yaw in [0.0_f32, 45.0, 90.0] {
            let mut cam = camera_at(yaw, pitch, 0.0);
            cam.up = up;
            let (right, up_axis) = billboard_basis(&cam);
            let (view_right, view_up) = view_axes(&cam);
            assert!(
                right.abs_diff_eq(view_right, 1e-4),
                "pitch {pitch} yaw {yaw}: {right:?}"
            );
            assert!(
                up_axis.abs_diff_eq(view_up, 1e-4),
                "pitch {pitch} yaw {yaw}: {up_axis:?}"
            );
        }
    }
}

#[test]
fn a_steep_roll_does_not_jump_the_billboards() {
    // A 0.02° roll at -84° stays within 1° of the unrolled basis.
    let (right, _) = billboard_basis(&camera_at(-90.0, -84.0, 0.02));
    let (flat, _) = billboard_basis(&camera_at(-90.0, -84.0, 0.0));
    assert!(right.dot(flat) > 1.0_f32.to_radians().cos());
}

#[test]
fn the_fallback_basis_is_unit_length_when_up_is_parallel() {
    let vertical = Camera::new(Vec3::ZERO, 0.0, 90.0);
    // `up` parallel to forward: the cross product is zero and the Z fallback runs.
    let mut parallel = camera_at(-90.0, 20.0, 0.0);
    parallel.up = parallel.forward();
    for cam in [vertical, parallel] {
        let (right, up) = billboard_basis(&cam);
        assert!((right.length() - 1.0).abs() < 1e-5 && (up.length() - 1.0).abs() < 1e-5);
        assert!(right.dot(up).abs() < 1e-5 && right.dot(cam.forward()).abs() < 1e-5);
    }
}

#[test]
fn a_rolled_view_turns_its_billboards_with_it() {
    let upright = billboard_basis(&camera(0.0));
    for roll in [30.0_f32, -30.0] {
        let (right, up) = billboard_basis(&camera(roll));
        let t = roll.to_radians();
        assert!((right.length() - 1.0).abs() < 1e-5 && (up.length() - 1.0).abs() < 1e-5);
        assert!(right.dot(up).abs() < 1e-5);
        assert!((right.dot(upright.0) - t.cos()).abs() < 1e-4, "roll {roll}");
        assert!((up.dot(upright.1) - t.cos()).abs() < 1e-4, "roll {roll}");
        // +30 tips the right toward +up.
        assert!((right.dot(upright.1) - t.sin()).abs() < 1e-4, "roll {roll}");
        assert!((up.dot(upright.0) + t.sin()).abs() < 1e-4, "roll {roll}");
    }
}
