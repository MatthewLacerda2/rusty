use glam::camera::rh::proj::directx;
use glam::{Mat4, Quat, Vec3};

use super::{overlap, steady_eye, Eye, Sphere, StillGlass};

fn seen(at: Vec3, yaw: f32, fov: f32) -> Mat4 {
    let turn = Quat::from_rotation_y(yaw) * Quat::from_rotation_x(-0.3);
    let world = Mat4::from_rotation_translation(turn, at);
    directx::perspective_infinite_reverse(fov, 1.6, 0.1) * world.inverse()
}

fn flat(at: Vec3, yaw: f32) -> Mat4 {
    let world = Mat4::from_rotation_translation(Quat::from_rotation_y(yaw), at);
    directx::orthographic(-8.0, 8.0, -5.0, 5.0, 100.0, 0.1) * world.inverse()
}

#[test]
fn a_camera_that_turns_or_zooms_is_steady_and_one_that_steps_is_not() {
    for at in [Vec3::ZERO, Vec3::new(240.0, 1.6, -7.0), Vec3::splat(3000.0)] {
        let now = seen(at, 0.4, 1.0);
        let Some(Eye::At(eye)) = steady_eye(now, now) else {
            panic!("a camera at rest at {at} travelled");
        };
        assert!(
            eye.distance(at) < 1e-3 + at.length() * 1e-5,
            "{eye} at {at}"
        );
        assert!(
            steady_eye(now, seen(at, 0.9, 1.0)).is_some(),
            "a turn at {at}"
        );
        assert!(
            steady_eye(now, seen(at, 0.4, 0.6)).is_some(),
            "a zoom at {at}"
        );
        for step in [Vec3::X, Vec3::Y, Vec3::Z] {
            let last = seen(at + step * 0.02, 0.4, 1.0);
            assert_eq!(steady_eye(now, last), None, "a step along {step} at {at}");
        }
    }
}

#[test]
fn an_orthographic_camera_slides_over_every_depth_alike() {
    let now = flat(Vec3::ZERO, 0.4);
    assert_eq!(steady_eye(now, now), Some(Eye::Parallel));
    let slid = flat(Vec3::new(0.3, 0.1, 0.0), 0.4);
    assert_eq!(steady_eye(now, slid), Some(Eye::Parallel));
    assert_eq!(steady_eye(now, flat(Vec3::ZERO, 0.5)), None, "a turn");
}

#[test]
fn a_degenerate_view_keeps_nothing() {
    let now = seen(Vec3::ZERO, 0.0, 1.0);
    assert_eq!(steady_eye(now, Mat4::NAN), None);
    assert_eq!(steady_eye(Mat4::ZERO, now), None);
}

#[test]
fn a_look_is_kept_when_the_last_frame_had_it() {
    let mut glass = StillGlass::default();
    let mut frame = |look: Option<u64>| {
        glass.begin();
        let kept = look.map(|look| glass.keeps(7, look));
        glass.end();
        kept
    };
    assert_eq!(frame(Some(1)), Some(false), "first seen");
    assert_eq!(frame(Some(1)), Some(true));
    assert_eq!(frame(Some(2)), Some(false), "it changed");
    assert_eq!(frame(Some(2)), Some(true));
    assert_eq!(frame(None), None);
    assert_eq!(frame(Some(2)), Some(false), "not drawn last frame");
}

#[test]
fn spheres_share_a_pixel_when_their_cones_meet() {
    let ball = |x: f32, z: f32, radius| Sphere {
        centre: Vec3::new(x, 0.0, z),
        radius,
    };
    let eye = Eye::At(Vec3::ZERO);
    let glass = ball(0.0, -4.0, 1.0);
    assert!(overlap(eye, glass, ball(0.0, -20.0, 0.5)), "behind it");
    assert!(!overlap(eye, glass, ball(8.0, -20.0, 0.5)), "beside it");
    assert!(
        overlap(eye, glass.grown(1.5), ball(8.0, -20.0, 0.5)),
        "bent"
    );
    assert!(
        overlap(eye, ball(0.0, 0.5, 1.0), ball(9.0, 0.0, 0.1)),
        "inside"
    );
    assert!(overlap(Eye::Parallel, glass, ball(8.0, -20.0, 0.5)));
    assert!(overlap(eye, glass, Sphere::around(None)), "no bounds");
}
