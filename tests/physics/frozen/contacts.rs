//! Frozen bodies against others: a stack, a character's push, waking, a lock changed in Play.

use rusty::components::CharacterControllerComponent;
use rusty::physics::move_character;

use super::*;

#[test]
fn a_stack_rests_on_a_body_frozen_in_the_air() {
    for rotation in [NONE, ALL] {
        let mut scene = Scene::new();
        let base = add_body(
            &mut scene,
            Vec3::Y * 3.0,
            Vec3::new(2.0, 0.5, 2.0),
            (ALL, rotation),
        );
        let boxes =
            [3.75, 4.75, 5.75].map(|y| add_body(&mut scene, Vec3::Y * y, Vec3::ONE, (NONE, NONE)));
        let mut physics = PhysicsWorld::from_scene(&scene);
        run(&mut physics, &mut scene, 300);
        assert!(at(&scene, base).abs_diff_eq(Vec3::Y * 3.0, 1e-5));
        for (id, y) in boxes.into_iter().zip([3.75, 4.75, 5.75]) {
            let p = at(&scene, id);
            assert!(p.abs_diff_eq(Vec3::Y * y, 0.03), "{rotation}: {p}, not {y}");
        }
    }
}

#[test]
fn a_character_does_not_move_a_frozen_body_it_walks_into() {
    let mut scene = Scene::new();
    add_floor(&mut scene);
    let block = add_body(
        &mut scene,
        Vec3::new(2.0, 1.0, 0.0),
        Vec3::splat(2.0),
        (ALL, ALL),
    );
    let id = scene.add_entity("Character".to_string());
    scene.world.transform_mut(id).unwrap().position = Vec3::Y * 1.1;
    let cc = CharacterControllerComponent::default();
    let radius = cc.radius;
    scene.world.set_character_controller(id, Some(cc));
    let mut physics = PhysicsWorld::from_scene(&scene);
    for _ in 0..120 {
        let motion = Vec3::new(4.0, -1.0, 0.0) * DT;
        move_character(Some(&physics), &mut scene, id, motion).unwrap();
        // What `controller_push.lua` writes on a body it hits.
        scene.world.rigidbody_mut(block).unwrap().velocity = Vec3::X * 2.0;
        run(&mut physics, &mut scene, 1);
    }
    let x = at(&scene, id).x;
    assert!(at(&scene, block).abs_diff_eq(Vec3::new(2.0, 1.0, 0.0), 1e-5));
    assert!(
        x > 0.3 && x < 1.0 - radius + 0.01,
        "stopped at its face: {x}"
    );
}

/// A fast heavy crate stops against a wall frozen on every axis; a sleeper touching the wall
/// falls once the wall is moved from under it.
#[test]
fn a_body_frozen_on_every_axis_is_immovable_and_wakes_what_it_touches() {
    let mut scene = Scene::new();
    let wall = add_body(&mut scene, Vec3::ZERO, Vec3::new(1.0, 1.0, 4.0), (ALL, ALL));
    let top = add_body(&mut scene, Vec3::Y, Vec3::ONE, (NONE, NONE));
    let mut physics = PhysicsWorld::from_scene(&scene);
    run(&mut physics, &mut scene, 300);
    assert_eq!(velocity(&scene, top).0, Vec3::ZERO, "asleep on it");

    let ram = add_body(
        &mut scene,
        Vec3::new(-3.0, 0.0, 1.5),
        Vec3::ONE,
        (NONE, NONE),
    );
    let mut rb = scene.world.rigidbody_mut(ram).unwrap();
    (rb.mass, rb.velocity, rb.use_gravity) = (1000.0, Vec3::X * 10.0, false);
    drop(rb);
    run(&mut physics, &mut scene, 60);
    assert!(at(&scene, wall).abs_diff_eq(Vec3::ZERO, 1e-5));
    assert!(at(&scene, ram).x < -0.9, "it went through the wall");
    assert!((at(&scene, top).y - 1.0).abs() < 0.02, "still on it");

    scene.world.transform_mut(wall).unwrap().position = Vec3::X * 20.0;
    run(&mut physics, &mut scene, 30);
    assert!(at(&scene, top).y < 0.5, "left asleep in the air");
}

#[test]
fn a_lock_changed_in_play_holds_from_the_next_step_and_its_end_wakes_the_body() {
    let mut scene = Scene::new();
    let id = add_body(&mut scene, Vec3::ZERO, Vec3::ONE, (NONE, NONE));
    let mut physics = PhysicsWorld::from_scene(&scene);
    run(&mut physics, &mut scene, 10);
    let caught = at(&scene, id).y;
    assert!(caught < -0.1, "falling");
    scene.world.rigidbody_mut(id).unwrap().freeze_position = Y;
    // Long enough to sleep.
    run(&mut physics, &mut scene, 200);
    assert_eq!(at(&scene, id).y, caught, "held from the first step");
    scene.world.rigidbody_mut(id).unwrap().freeze_position = NONE;
    run(&mut physics, &mut scene, 30);
    assert!(at(&scene, id).y < caught - 1.0, "never woke");
}
