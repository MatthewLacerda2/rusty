use super::super::camera_for_entity;
use super::*;
use crate::create::default_camera;
use glam::{EulerRot, Quat};
use rusty_components::transform::from_euler_degrees;

fn scene_with_camera() -> (Scene, u32) {
    let mut scene = Scene::new();
    let id = scene.add_entity("Cam".to_string());
    scene.world.set_camera(id, Some(default_camera()));
    (scene, id)
}

#[test]
fn a_rolled_entity_rolls_its_view_and_reads_back_the_roll() {
    for roll in [30.0_f32, -30.0, 170.0, -170.0] {
        let (mut scene, id) = scene_with_camera();
        scene.world.transform_mut(id).expect("t").rotation = look_rotation(40.0, 15.0, roll);
        let base = Camera::new(Vec3::ZERO, 0.0, 0.0);
        let cam = game_camera_from_scene(&base, &scene);
        assert!((cam.roll() - roll).abs() < 1e-3, "{roll}: {}", cam.roll());
        assert!((cam.up.length() - 1.0).abs() < 1e-5);
    }
}

#[test]
fn roll_matches_transform_set_rotation_sign() {
    // `Transform.SetRotation(pitch, yaw, roll)` on an upright camera is what `SetRoll` writes.
    for (yaw, pitch, roll) in [(30.0_f32, 10.0_f32, 25.0_f32), (-120.0, -35.0, -60.0)] {
        let by_transform = from_euler_degrees(Vec3::new(pitch, -90.0 - yaw, roll));
        assert!(by_transform.abs_diff_eq(look_rotation(yaw, pitch, roll), 1e-5));
        let (_, _, z) = by_transform.to_euler(EulerRot::YXZ);
        assert!((z.to_degrees() - roll).abs() < 1e-3);
    }
}

#[test]
fn an_unrolled_view_is_exactly_upright() {
    for (yaw, pitch) in [(0.0_f32, 0.0_f32), (135.0, 30.0), (-45.0, -60.0)] {
        let (mut scene, id) = scene_with_camera();
        scene.world.transform_mut(id).expect("t").rotation = look_rotation(yaw, pitch, 0.0);
        let cam = camera_for_entity(&Camera::new(Vec3::ZERO, 0.0, 0.0), &scene, id).unwrap();
        assert_eq!(cam.up, Vec3::Y, "yaw {yaw} pitch {pitch}");
        assert_eq!(cam.roll(), 0.0);
    }
}

#[test]
fn a_rolled_parent_rolls_a_child_camera() {
    let (mut scene, id) = scene_with_camera();
    let rig = scene.add_entity("Rig".to_string());
    scene.world.transform_mut(rig).expect("t").rotation =
        Quat::from_rotation_z(30.0_f32.to_radians());
    scene.set_parent(id, Some(rig)).expect("parent");
    let cam = game_camera_from_scene(&Camera::new(Vec3::ZERO, 0.0, 0.0), &scene);
    assert!((cam.roll() - 30.0).abs() < 1e-3, "roll {}", cam.roll());
}

#[test]
fn a_scaled_parent_does_not_change_the_up_length() {
    let (mut scene, id) = scene_with_camera();
    let rig = scene.add_entity("Rig".to_string());
    {
        let mut t = scene.world.transform_mut(rig).expect("t");
        t.rotation = Quat::from_rotation_z(20.0_f32.to_radians());
        t.scale = Vec3::new(1.0, 2.0, 3.0);
    }
    scene.set_parent(id, Some(rig)).expect("parent");
    let cam = game_camera_from_scene(&Camera::new(Vec3::ZERO, 0.0, 0.0), &scene);
    assert!((cam.up.length() - 1.0).abs() < 1e-5, "{:?}", cam.up);
}

#[test]
fn yaw_and_pitch_keep_the_roll_the_caller_passes() {
    let (mut scene, _) = scene_with_camera();
    let mut camera = Camera::new(Vec3::ZERO, 0.0, 0.0);
    set_view_orientation(&mut camera, &mut scene, 30.0, 10.0, 30.0);
    assert!((game_camera_from_scene(&camera, &scene).roll() - 30.0).abs() < 1e-3);

    // A SetYaw passes the roll the view has now; the view comes back rolled the same.
    let now = game_camera_from_scene(&camera, &scene);
    set_view_orientation(&mut camera, &mut scene, -80.0, now.pitch, now.roll());
    let after = game_camera_from_scene(&camera, &scene);
    assert!((after.yaw + 80.0).abs() < 1e-3);
    assert!((after.roll() - 30.0).abs() < 1e-3, "roll {}", after.roll());
}

#[test]
fn a_free_camera_takes_a_roll_without_an_entity() {
    let mut empty = Scene::new();
    let mut free = Camera::new(Vec3::ONE, 0.0, 0.0);
    set_view_orientation(&mut free, &mut empty, 0.0, 0.0, 45.0);
    assert!((free.roll() - 45.0).abs() < 1e-3);
    set_view_orientation(&mut free, &mut empty, 0.0, 0.0, 0.0);
    assert_eq!(free.up, Vec3::Y);
}

#[test]
fn roll_round_trips_through_up() {
    let forward = Camera::new(Vec3::ZERO, 70.0, -25.0).forward();
    for roll in [-150.0_f32, -90.0, -1.0, 0.5, 90.0, 179.0] {
        let up = up_for_roll(forward, roll);
        assert!((roll_of_up(forward, up) - roll).abs() < 1e-3, "{roll}");
    }
}

#[test]
fn a_roll_survives_yaw_under_a_scaled_parent() {
    for scale in [Vec3::new(1.0, 2.0, 1.0), Vec3::new(2.0, 1.0, 1.0)] {
        let (mut scene, id) = scene_with_camera();
        let rig = scene.add_entity("Rig".to_string());
        scene.world.transform_mut(rig).expect("t").scale = scale;
        scene.set_parent(id, Some(rig)).expect("parent");
        let mut base = Camera::new(Vec3::ZERO, 0.0, 0.0);
        set_view_orientation(&mut base, &mut scene, 0.0, 0.0, 30.0);
        for k in 1..=10 {
            let yaw = -90.0 + 7.0 * k as f32;
            let roll = base.roll();
            set_view_orientation(&mut base, &mut scene, yaw, 0.0, roll);
        }
        let read = game_camera_from_scene(&base, &scene).roll();
        assert!((read - 30.0).abs() < 1e-2, "{scale:?}: {read}");
    }
}

#[test]
fn a_rolled_view_tilts_its_right() {
    let upright = Camera::new(Vec3::ZERO, -90.0, 0.0);
    for roll in [30.0_f32, -30.0] {
        let (mut scene, _) = scene_with_camera();
        let mut base = Camera::new(Vec3::ZERO, -90.0, 0.0);
        set_view_orientation(&mut base, &mut scene, -90.0, 0.0, roll);
        let cam = game_camera_from_scene(&base, &scene);
        let t = roll.to_radians();
        assert!(
            (cam.right().dot(upright.right()) - t.cos()).abs() < 1e-4,
            "roll {roll}"
        );
        // The sign: +30 tips the right toward +up, -30 toward -up.
        assert!(
            (cam.right().dot(upright.up) - t.sin()).abs() < 1e-4,
            "roll {roll}"
        );
    }
}
