use glam::camera::rh::proj::directx;
use glam::{Mat4, Quat, Vec3};

use super::{overlap, steady_eye, Eye, Sphere};
use crate::motion::glass::{StackCamera, StillGlass};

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

const BASE: StackCamera = StackCamera {
    eye: Some(Eye::Parallel),
    fixed: true,
    traces: false,
    overlay: false,
};
const OVERLAY: StackCamera = StackCamera {
    overlay: true,
    ..BASE
};

#[test]
fn an_overlay_is_steady_only_over_cameras_that_neither_travel_nor_turn() {
    let eye_over = |lower: &[StackCamera], top| {
        let mut glass = StillGlass::default();
        glass.begin();
        lower.iter().for_each(|&camera| glass.see_from(camera));
        glass.see_from(top);
        glass.eye().is_some()
    };
    let turned = StackCamera {
        fixed: false,
        ..BASE
    };
    let travelled = StackCamera { eye: None, ..BASE };
    assert!(eye_over(&[], turned), "a turn alone");
    assert!(eye_over(&[BASE, OVERLAY], OVERLAY));
    for moved in [turned, travelled] {
        assert!(!eye_over(&[moved], OVERLAY));
        assert!(!eye_over(&[moved, OVERLAY], OVERLAY), "two under it");
        assert!(eye_over(&[moved], BASE), "it clears what they drew");
    }
}

#[test]
fn an_overlay_learns_what_stirred_under_it_once_it_asked() {
    let mut glass = StillGlass::default();
    let mut frame = |stirs: bool, top: StackCamera| {
        glass.begin();
        glass.see_from(BASE);
        let watched = glass.watched();
        glass.stir(stirs);
        assert!(!glass.lower_stirred(), "the base draws over nothing");
        glass.see_from(top);
        glass.shows(true);
        (watched, glass.lower_stirred())
    };
    assert_eq!(frame(false, OVERLAY), (false, true), "nobody looked");
    assert_eq!(frame(false, OVERLAY), (true, false));
    assert_eq!(frame(true, OVERLAY), (true, true));
    assert_eq!(frame(true, BASE), (true, false), "it cleared the picture");
    assert_eq!(frame(false, OVERLAY), (false, true), "nobody asked");
}

#[test]
fn the_rays_moved_when_their_generation_did() {
    let mut glass = StillGlass::default();
    let mut frame = |generation| {
        glass.begin();
        glass.rays_moved(generation)
    };
    assert_eq!([4, 4, 5, 5].map(&mut frame), [true, false, true, false]);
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
