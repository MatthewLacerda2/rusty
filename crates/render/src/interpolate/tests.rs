use glam::Vec3;

use super::*;
use rusty_components::CameraComponent;
use rusty_scene::create::{create_entity, Primitive};

fn scene_with_box() -> (Scene, u32) {
    let mut scene = Scene::new();
    let id = create_entity(&mut scene, "Box", Some(Primitive::Box));
    (scene, id)
}

fn place(scene: &mut Scene, id: u32, x: f32) {
    scene.world.transform_mut(id).unwrap().position = Vec3::new(x, 0.0, 0.0);
}

fn drawn_x(poses: &DrawPoses, scene: &Scene, id: u32) -> f32 {
    poses.world(scene, id).w_axis.x
}

fn moved(x: f32) -> (Scene, u32, DrawPoses) {
    let (mut scene, id) = scene_with_box();
    let mut poses = DrawPoses::default();
    poses.record(&scene);
    place(&mut scene, id, x);
    poses.record(&scene);
    (scene, id, poses)
}

#[test]
fn a_moving_entity_is_drawn_between_its_last_two_ticks() {
    let (scene, id, mut poses) = moved(1.0);
    poses.set_alpha(0.25);
    assert!((drawn_x(&poses, &scene, id) - 0.25).abs() < 1e-5);
    poses.set_alpha(0.0);
    assert!(
        drawn_x(&poses, &scene, id).abs() < 1e-5,
        "alpha 0 is the tick before"
    );
    poses.set_alpha(1.0);
    assert_eq!(poses.world(&scene, id), scene.world.local_to_world(id));
}

#[test]
fn a_scaled_and_turned_entity_keeps_its_scale_between_ticks() {
    let (mut scene, id) = scene_with_box();
    {
        let mut t = scene.world.transform_mut(id).unwrap();
        (t.scale, t.rotation) = (Vec3::new(2.0, 0.5, 1.0), glam::Quat::from_rotation_y(0.3));
    }
    let before = scene.world.local_to_world(id);
    let mut poses = DrawPoses::default();
    poses.record(&scene);
    place(&mut scene, id, 1.0);
    poses.record(&scene);
    poses.set_alpha(0.0);
    assert!(
        poses.world(&scene, id).abs_diff_eq(before, 1e-5),
        "alpha 0: the tick before"
    );
}

#[test]
fn a_spawn_and_the_first_tick_are_drawn_where_they_are() {
    let (mut scene, first) = scene_with_box();
    let mut poses = DrawPoses::default();
    poses.set_alpha(0.5);
    poses.record(&scene);
    assert_eq!(
        poses.world(&scene, first),
        scene.world.local_to_world(first)
    );
    let spawned = create_entity(&mut scene, "Late", Some(Primitive::Box));
    place(&mut scene, spawned, 1.0);
    poses.record(&scene);
    assert_eq!(
        poses.world(&scene, spawned),
        scene.world.local_to_world(spawned)
    );
}

#[test]
fn an_entity_that_stops_is_drawn_at_its_pose_and_reposed_once() {
    let (mut scene, id, mut poses) = moved(1.0);
    poses.set_alpha(0.5);
    assert!(
        poses.repose(&scene).contains(&id),
        "moving: re-posed every frame"
    );
    poses.record(&scene);
    assert_eq!(poses.world(&scene, id), scene.world.local_to_world(id));
    assert!(
        poses.repose(&scene).contains(&id),
        "drawn blended last frame: once more"
    );
    assert!(poses.repose(&scene).is_empty());
    place(&mut scene, id, 1.5);
    poses.record(&scene);
    poses.clear();
    assert_eq!(poses.world(&scene, id), scene.world.local_to_world(id));
}

#[test]
fn another_scene_is_never_blended_and_keeps_what_is_owed() {
    let (scene, id, mut poses) = moved(1.0);
    poses.set_alpha(0.5);
    assert!(poses.repose(&scene).contains(&id));
    let (other, other_id) = scene_with_box();
    assert_eq!(
        poses.world(&other, other_id),
        other.world.local_to_world(other_id)
    );
    assert!(poses.repose(&other).is_empty());
    poses.clear();
    assert!(
        poses.repose(&scene).contains(&id),
        "the sim's scene still re-poses it"
    );
}

#[test]
fn a_camera_entity_is_posed_blended() {
    let mut scene = Scene::new();
    let id = create_entity(&mut scene, "Eye", None);
    scene.world.set_camera(id, Some(CameraComponent::default()));
    let mut poses = DrawPoses::default();
    poses.record(&scene);
    place(&mut scene, id, 1.0);
    poses.record(&scene);
    poses.set_alpha(0.5);
    let base = Camera::new(Vec3::ZERO, 0.0, 0.0);
    let mut camera = rusty_scene::game_camera_from_scene(&base, &scene);
    poses.pose_camera(&mut camera, &scene, id);
    assert!(
        (camera.position.x - 0.5).abs() < 1e-5,
        "{:?}",
        camera.position
    );
    poses.set_alpha(1.0);
    let live = rusty_scene::game_camera_from_scene(&base, &scene);
    let mut at_live = live.clone();
    poses.pose_camera(&mut at_live, &scene, id);
    assert_eq!(at_live.position, live.position);
}

#[test]
fn a_rolled_camera_under_a_scaled_parent_keeps_its_roll_between_ticks() {
    let mut scene = Scene::new();
    let rig = create_entity(&mut scene, "Rig", None);
    let id = create_entity(&mut scene, "Eye", None);
    scene.world.set_camera(id, Some(CameraComponent::default()));
    scene.set_parent(id, Some(rig)).unwrap();
    scene.world.transform_mut(rig).unwrap().scale = Vec3::new(1.0, 2.0, 1.0);
    scene.world.transform_mut(id).unwrap().rotation =
        glam::Quat::from_rotation_z(30f32.to_radians());
    let mut poses = DrawPoses::default();
    poses.record(&scene);
    place(&mut scene, id, 1.0);
    poses.record(&scene);
    poses.set_alpha(0.5);
    let base = Camera::new(Vec3::ZERO, 0.0, 0.0);
    let mut camera = rusty_scene::game_camera_from_scene(&base, &scene);
    poses.pose_camera(&mut camera, &scene, id);
    assert!((camera.roll() - 30.0).abs() < 1e-3, "{}", camera.roll());
}

#[test]
fn a_lost_pose_is_never_blended_through() {
    let turned = |angle| Pose {
        pos: Vec3::ZERO,
        rot: glam::Quat::from_rotation_y(angle),
        scale: Vec3::ONE,
    };
    assert!(
        finite(turned(std::f32::consts::PI * 0.75)),
        "a fast turn blends"
    );
    let lost = Pose {
        pos: Vec3::splat(f32::NAN),
        ..turned(0.0)
    };
    assert!(!finite(lost));
}
