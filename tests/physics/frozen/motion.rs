use glam::{Quat, Vec3};
use rusty::physics::velocity_change;

use super::*;

fn axis(i: usize) -> BVec3 {
    BVec3::new(i == 0, i == 1, i == 2)
}

#[test]
fn a_velocity_written_along_a_frozen_axis_moves_nothing_and_reads_back_zero() {
    let (v, w) = (Vec3::new(1.0, 2.0, 3.0), Vec3::new(0.3, 0.2, 0.1));
    for i in 0..3 {
        for frozen in [(axis(i), NONE), (NONE, axis(i))] {
            let mut scene = Scene::new();
            let id = add_body(&mut scene, Vec3::ZERO, Vec3::ONE, frozen);
            let mut physics = PhysicsWorld::from_scene(&scene);
            let mut rb = scene.world.rigidbody_mut(id).unwrap();
            (rb.velocity, rb.angular_velocity, rb.use_gravity) = (v, w, false);
            rb.angular_drag = 0.0;
            drop(rb);
            run(&mut physics, &mut scene, 1);
            let (lin, ang) = velocity(&scene, id);
            let want = |on: BVec3, v: Vec3| Vec3::select(on, Vec3::ZERO, v);
            assert!(lin.abs_diff_eq(want(frozen.0, v), 1e-5), "{frozen:?} {lin}");
            assert!(ang.abs_diff_eq(want(frozen.1, w), 1e-5), "{frozen:?} {ang}");
            let moved = at(&scene, id);
            assert!(moved.abs_diff_eq(want(frozen.0, v) * DT, 1e-5), "{moved}");
        }
    }
}

#[test]
fn gravity_does_not_pull_a_body_along_a_frozen_axis() {
    let mut scene = Scene::new();
    let id = add_body(&mut scene, Vec3::Y * 3.0, Vec3::ONE, (Y, NONE));
    scene.world.rigidbody_mut(id).unwrap().velocity = Vec3::X;
    let mut physics = PhysicsWorld::from_scene(&scene);
    run(&mut physics, &mut scene, 60);
    let p = at(&scene, id);
    assert_eq!(p.y, 3.0, "hangs where it is");
    assert!((p.x - 1.0).abs() < 0.01, "and slides on: {p}");
}

/// Its inertia is uneven about the world's Y, which would tip a free body.
#[test]
fn a_tilted_body_spins_about_its_one_free_axis_alone() {
    let mut scene = Scene::new();
    let frozen = (ALL, !Y);
    let id = add_body(&mut scene, Vec3::ZERO, Vec3::new(3.0, 0.2, 1.0), frozen);
    let tilt = Quat::from_rotation_z(0.5) * Quat::from_rotation_x(0.3);
    scene.world.transform_mut(id).unwrap().rotation = tilt;
    scene.world.rigidbody_mut(id).unwrap().angular_velocity = Vec3::Y * 6.0;
    let mut physics = PhysicsWorld::from_scene(&scene);
    let rise = (tilt * Vec3::X).y;
    for _ in 0..300 {
        run(&mut physics, &mut scene, 1);
        let (_, w) = velocity(&scene, id);
        assert_eq!((w.x, w.z), (0.0, 0.0), "turns about a frozen axis");
        let q = scene.world.transform(id).unwrap().rotation;
        let now = (q * Vec3::X).y;
        assert!((now - rise).abs() < 1e-3, "tipped from {rise} to {now}");
    }
    assert!(velocity(&scene, id).1.y > 1.0, "it still spins");
}

#[test]
fn an_impulse_at_a_point_leaves_the_frozen_axes_out() {
    let mut scene = Scene::new();
    let size = Vec3::new(3.0, 0.2, 1.0);
    let id = add_body(&mut scene, Vec3::ZERO, size, (Y, axis(0)));
    let tilt = Quat::from_rotation_z(0.5) * Quat::from_rotation_y(0.4);
    scene.world.transform_mut(id).unwrap().rotation = tilt;
    let mut physics = PhysicsWorld::from_scene(&scene);
    run(&mut physics, &mut scene, 1);
    let push = |impulse, point| velocity_change(&scene, Some(&physics), id, (impulse, point));
    let (dv, dw) = push(Vec3::ONE, Vec3::ZERO).unwrap();
    assert!(dv.abs_diff_eq(Vec3::new(1.0, 0.0, 1.0), 1e-4), "{dv}");
    assert!(dw.length() < 1e-4, "through its centre: {dw}");
    // About X alone: the tilted inertia would turn a free body about Y and Z too.
    let (_, dw) = push(Vec3::Y, Vec3::NEG_Z).unwrap();
    assert!(dw.length() < 1e-4, "about the frozen axis: {dw}");
    let (_, dw) = push(Vec3::Y, Vec3::X).unwrap();
    assert!(dw.x == 0.0 && dw.z > 0.1, "about a free one: {dw}");
}

/// Elsewhere the solver owns a dynamic body's pose.
#[test]
fn a_transform_write_moves_a_body_along_its_frozen_axes() {
    let turned = Quat::from_rotation_y(90f32.to_radians());
    let to = Vec3::new(1.0, 2.0, 3.0);
    let cases = [(ALL, ALL), (Y, NONE), (NONE, !Y), (NONE, NONE)];
    for parented in [false, true] {
        for frozen in cases {
            let mut scene = Scene::new();
            let id = add_body(&mut scene, Vec3::ZERO, Vec3::ONE, frozen);
            scene.world.rigidbody_mut(id).unwrap().use_gravity = false;
            if parented {
                let parent = scene.add_entity("Parent".to_string());
                let mut t = scene.world.transform_mut(parent).unwrap();
                (t.position, t.rotation) = (Vec3::splat(7.3), Quat::from_rotation_x(0.7));
                drop(t);
                scene.set_parent(id, Some(parent)).unwrap();
            }
            let start = scene.world.world_pose(id).unwrap();
            let position = Vec3::select(frozen.0, to, start.pos);
            let rotation = if frozen.1.any() { turned } else { start.rot };
            let scene = std::rc::Rc::new(std::cell::RefCell::new(scene));
            let mut game = crate::play::playing(scene.clone(), 5.0);
            crate::play::run(&mut game, 5);
            let line = format!(
                "Transform.SetPosition({id}, 1, 2, 3) Transform.SetRotation({id}, 0, 90, 0)"
            );
            game.script_manager().eval(&line).unwrap();
            crate::play::run(&mut game, 60);
            let pose = scene.borrow().world.world_pose(id).unwrap();
            let what = format!("{frozen:?}, parented {parented}: {pose:?}");
            assert!(pose.pos.abs_diff_eq(position, 1e-4), "{what}");
            assert!(pose.rot.angle_between(rotation) < 2e-3, "{what}");
        }
    }
}

/// Nothing writes it, so nothing may keep it awake.
#[test]
fn a_frozen_body_under_a_turned_parent_sleeps() {
    let mut scene = Scene::new();
    let parent = scene.add_entity("Parent".to_string());
    let mut t = scene.world.transform_mut(parent).unwrap();
    (t.position, t.rotation) = (Vec3::splat(700.3), Quat::from_rotation_x(0.7));
    drop(t);
    let id = add_body(&mut scene, Vec3::ONE, Vec3::ONE, (ALL, NONE));
    scene.set_parent(id, Some(parent)).unwrap();
    scene.world.rigidbody_mut(id).unwrap().angular_velocity = Vec3::Y * 0.01;
    let mut physics = PhysicsWorld::from_scene(&scene);
    run(&mut physics, &mut scene, 300);
    // rapier zeroes a body's velocity as it puts it to sleep.
    assert_eq!(velocity(&scene, id), (Vec3::ZERO, Vec3::ZERO));
}
