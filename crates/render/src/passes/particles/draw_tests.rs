use super::*;
use glam::Vec3;
use rusty_scene::Camera;

/// The camera looking down -Z (yaw -90) and tilted `roll` degrees about its view axis.
fn camera(roll: f32) -> Camera {
    let mut cam = Camera::new(Vec3::ZERO, -90.0, 20.0);
    let f = cam.forward();
    let up0 = (Vec3::Y - f * f.y).normalize();
    let right0 = f.cross(up0);
    if roll != 0.0 {
        let (c, s) = (roll.to_radians().cos(), roll.to_radians().sin());
        cam.up = up0 * c + right0 * s;
    }
    cam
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
fn a_rolled_view_turns_its_billboards_with_it() {
    let upright = billboard_basis(&camera(0.0));
    let rolled = billboard_basis(&camera(30.0));
    let (right, up) = rolled;
    assert!((right.length() - 1.0).abs() < 1e-5 && (up.length() - 1.0).abs() < 1e-5);
    assert!(right.dot(up).abs() < 1e-5);
    assert!((right.dot(upright.0) - 30.0_f32.to_radians().cos()).abs() < 1e-4);
    assert!((up.dot(upright.1) - 30.0_f32.to_radians().cos()).abs() < 1e-4);
}
