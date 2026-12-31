use glam::{BVec3, Vec3};

use super::super::world::PhysicsWorld;
use super::load::anchor_torque;
use rusty_components::{
    ColliderComponent, ColliderShape, JointComponent, JointKind, RigidBodyComponent,
};
use rusty_scene::Scene;

const DT: f32 = 1.0 / 60.0;
const WEIGHT: f32 = 9.81;

fn cube(scene: &mut Scene, pos: Vec3) -> u32 {
    let id = scene.add_entity("Cube".to_string());
    scene.world.transform_mut(id).unwrap().position = pos;
    let collider = ColliderComponent {
        shape: ColliderShape::Box { size: Vec3::ONE },
        ..rusty_scene::create::default_collider()
    };
    scene.world.set_collider(id, Some(collider));
    let rb = RigidBodyComponent {
        is_kinematic: false,
        ..rusty_scene::create::defaults::default_rigidbody()
    };
    scene.world.set_rigidbody(id, Some(rb));
    id
}

fn off_pivot(kind: JointKind, axis: Vec3, lever: f32) -> (Scene, u32) {
    let mut scene = Scene::new();
    let id = cube(&mut scene, Vec3::new(lever, 10.0, 0.0));
    let j = JointComponent {
        kind,
        anchor: -Vec3::X * lever,
        axis,
        ..Default::default()
    };
    scene.world.set_joint(id, Some(j));
    (scene, id)
}

fn torque_after(scene: &mut Scene, id: u32, ticks: usize) -> f32 {
    let mut world = PhysicsWorld::from_scene(scene);
    for _ in 0..ticks {
        assert!(world.step(scene, DT).joint_breaks.is_empty());
    }
    let substep = DT / world.integration_parameters.num_solver_iterations as f32;
    let live = world.impulse_joints.get(world.joints[&id].handle).unwrap();
    anchor_torque(live, &world.bodies).length() / substep
}

fn near(got: f32, want: f32) -> bool {
    (got - want).abs() < 0.02 * want.max(1.0)
}

#[test]
fn a_weld_off_its_pivot_carries_weight_times_lever() {
    for lever in [1.0, 2.0] {
        let (mut scene, id) = off_pivot(JointKind::Fixed, Vec3::X, lever);
        let t = torque_after(&mut scene, id, 30);
        assert!(near(t, WEIGHT * lever), "lever {lever} m: {t} N·m");
    }
    let (mut scene, id) = off_pivot(JointKind::Fixed, Vec3::X, 0.0);
    let t = torque_after(&mut scene, id, 30);
    assert!(t < 0.01, "welded at its centre, no lever: {t} N·m");
}

#[test]
fn only_locked_rotation_carries_torque() {
    let (mut held, id) = off_pivot(JointKind::Hinge, Vec3::Y, 1.0);
    let t = torque_after(&mut held, id, 1);
    assert!(near(t, WEIGHT), "hinge across the twist: {t}");
    for (kind, axis) in [(JointKind::Hinge, Vec3::Z), (JointKind::Ball, Vec3::X)] {
        let (mut free, id) = off_pivot(kind, axis, 1.0);
        let t = torque_after(&mut free, id, 1);
        assert!(t < 0.01, "{kind:?} about {axis}: {t}");
    }
}

#[test]
fn a_weld_between_two_moving_bodies_reads_the_same() {
    let mut scene = Scene::new();
    let a = cube(&mut scene, Vec3::new(0.0, 10.0, 0.0));
    let b = cube(&mut scene, Vec3::new(1.5, 10.0, 0.0));
    scene.world.set_joint(a, Some(JointComponent::default()));
    let weld = JointComponent {
        connected_body: Some(a),
        anchor: Vec3::new(-1.5, 0.0, 0.0),
        ..Default::default()
    };
    scene.world.set_joint(b, Some(weld));
    let t = torque_after(&mut scene, b, 60);
    assert!(near(t, WEIGHT * 1.5), "{t} N·m");
}

#[test]
fn a_weld_breaks_past_its_torque_and_not_before() {
    let rated = |break_torque: f32| {
        let (mut scene, id) = off_pivot(JointKind::Fixed, Vec3::X, 1.0);
        scene.world.joint_mut(id).unwrap().break_torque = break_torque;
        let mut world = PhysicsWorld::from_scene(&scene);
        let breaks: Vec<_> = (0..60)
            .flat_map(|_| world.step(&mut scene, DT).joint_breaks)
            .collect();
        (scene, id, breaks)
    };
    let (strong, id, breaks) = rated(15.0);
    assert!(
        breaks.is_empty() && strong.world.has_joint(id),
        "{breaks:?}"
    );

    let (weak, id, breaks) = rated(5.0);
    assert_eq!(breaks.len(), 1, "breaks once: {breaks:?}");
    assert!(near(breaks[0].torque, WEIGHT), "{breaks:?}");
    assert!(near(breaks[0].force, WEIGHT), "the force reads true too");
    assert!(!weak.world.has_joint(id), "a broken joint is destroyed");
}

#[test]
fn a_joint_to_a_frozen_body_reads_what_hangs_from_it_and_not_the_body_s_own_weight() {
    for (frozen, weighs) in [
        (BVec3::new(false, true, false), true),
        (BVec3::TRUE, true),
        (BVec3::TRUE, false),
    ] {
        let mut scene = Scene::new();
        let hook = cube(&mut scene, Vec3::new(0.0, 10.0, 0.0));
        scene.world.rigidbody_mut(hook).unwrap().freeze_position = frozen;
        let id = cube(&mut scene, Vec3::new(0.0, 8.5, 0.0));
        scene.world.rigidbody_mut(id).unwrap().use_gravity = weighs;
        let j = JointComponent {
            connected_body: Some(hook),
            break_force: WEIGHT * 0.1,
            ..Default::default()
        };
        scene.world.set_joint(id, Some(j));
        let mut world = PhysicsWorld::from_scene(&scene);
        let breaks = world.step(&mut scene, DT).joint_breaks;
        let force = breaks.first().map_or(0.0, |b| b.force);
        let want = if weighs { WEIGHT } else { 0.0 };
        assert!(near(force, want), "{frozen}: {force} N, not {want}");
    }
}
