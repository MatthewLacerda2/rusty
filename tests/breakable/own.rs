//! A whole whose own `OnTakeDamage` breaks or destroys it.

use glam::Vec3;
use rusty::scene::Scene;

use super::{eval, loose, vase};
use crate::damage::{play, static_box};
use crate::play::attach_script;

/// Counts its own health and breaks itself, as the engine keeps none.
const BREAKS: &str = "return { OnTakeDamage = function(id, n) Breakable.Break(id) return n end }";

/// The loose pieces' linear and angular velocity after `hit` on a vase running `script`, with a
/// second receiver under the same whole when `handle`.
fn thrown(script: Option<&str>, handle: bool, hit: &str) -> Vec<[Vec3; 2]> {
    let mut scene = Scene::new();
    let id = vase(&mut scene, Vec3::new(1.5, 0.3, 0.0));
    scene.world.breakable_mut(id).unwrap().impulse = 0.0;
    let body = rusty::edit::authoring::default_rigidbody();
    scene.world.set_rigidbody(id, Some(body));
    if handle {
        let quiet = "return { OnTakeDamage = function() end }";
        let handle = static_box(&mut scene, Vec3::ZERO, Vec3::splat(0.1), Some(quiet));
        scene.world.set_static(handle, false);
        scene.set_parent(handle, Some(id)).unwrap();
        // Clear of the whole, which would cover it from the blast.
        scene.world.transform_mut(handle).unwrap().position = Vec3::new(-0.5, 0.6, 0.0);
    }
    if let Some(source) = script {
        attach_script(&mut scene, id, "own.lua", source);
    }
    let game = play(scene);
    eval(&game, &format!("local id = {id} {hit}"));
    let scene = game.world.scene.borrow();
    assert!(scene.world.breakable(id).unwrap().broken);
    let ids = loose(&scene).into_iter();
    ids.map(|p| {
        let rb = scene.world.rigidbody(p).unwrap();
        [rb.velocity, rb.angular_velocity]
    })
    .collect()
}

fn assert_same_push(own: &[[Vec3; 2]], engine: &[[Vec3; 2]]) {
    assert_eq!((own.len(), engine.len()), (10, 10));
    for (a, b) in own.iter().zip(engine) {
        assert!(b[0].length() > 0.2, "pushed: {b:?}");
        let near = |i: usize| a[i].abs_diff_eq(b[i], 1e-3);
        assert!(near(0) && near(1), "{a:?} and {b:?}");
    }
}

#[test]
fn a_blast_pushes_the_pieces_once_whoever_breaks_the_whole() {
    let hit = "Damage.ApplyRadial(0, 0.2, 0, 50, { outer = 3, impulse = 0.5 })";
    let engine = thrown(None, false, hit);
    assert_same_push(&thrown(Some(BREAKS), false, hit), &engine);
    assert_same_push(&thrown(Some(BREAKS), true, hit), &engine);
}

#[test]
fn a_shots_push_reaches_the_pieces_whoever_breaks_the_whole() {
    let hit = "Damage.ApplyPoint({ id = id, point = { x = 1.5, y = 0.6, z = 0.1 } }, \
        25, 1, 0, 0, { impulse = 2 })";
    assert_same_push(&thrown(Some(BREAKS), false, hit), &thrown(None, false, hit));
}

#[test]
fn a_whole_its_script_destroyed_does_not_break() {
    let mut scene = Scene::new();
    let id = vase(&mut scene, Vec3::Y);
    let source = "return { \
        OnTakeDamage = function(id, n) Scene.DestroyEntity(id) return n end, \
        OnBreak = function() BROKE = true end }";
    attach_script(&mut scene, id, "gone.lua", source);
    let mut game = play(scene);
    let line = format!("Damage.Apply({id}, 25) return Breakable.Break({id}), BROKE");
    assert_eq!(eval(&game, &line), "false, nil");
    crate::play::run(&mut game, 1);
    let scene = game.world.scene.borrow();
    assert!(!scene.world.contains(id) && loose(&scene).is_empty());
}
