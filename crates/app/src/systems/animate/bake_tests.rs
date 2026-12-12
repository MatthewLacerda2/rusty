//! The *Bake Into Pose* switches through the script API, and saved with the scene.

use std::cell::RefCell;
use std::rc::Rc;

use super::agent_tests::agent_scene;
use super::tests::{lunging, play};
use crate::game::game_tests::{world_with, DT};
use rusty_components::AnimatorComponent;
use rusty_scene::Scene;

#[test]
fn a_script_bakes_the_travel_into_the_pose_and_the_entity_stays_put() {
    let mut scene = Scene::new();
    let guard = lunging(&mut scene);
    let scene = Rc::new(RefCell::new(scene));
    let mut gw = world_with(Rc::clone(&scene));
    gw.set_playing(true);
    gw.tick(DT);
    let call = |gw: &crate::GameWorld, f: &str, arg: &str| {
        let line = format!("return (Animator.{f}({guard}{arg}))");
        gw.script_manager().eval(&line).unwrap()
    };
    assert_eq!(call(&gw, "GetBakePositionXZIntoPose", ""), "false");
    call(&gw, "SetBakePositionXZIntoPose", ", true");
    call(&gw, "SetBakeRotationIntoPose", ", true");
    assert_eq!(call(&gw, "GetBakePositionXZIntoPose", ""), "true");
    assert_eq!(call(&gw, "GetBakeRotationIntoPose", ""), "true");
    call(&gw, "SetBakeRotationIntoPose", ", false");
    assert_eq!(call(&gw, "GetBakeRotationIntoPose", ""), "false");
    let before = scene.borrow().world.world_position(guard);
    gw.tick(DT);
    let after = scene.borrow().world.world_position(guard);
    assert_eq!(after, before, "the travel stayed in the pose");
    let dx: f32 = call(&gw, "GetRootMotion", "").parse().unwrap();
    assert_eq!(dx, 0.0, "a baked part is not measured");
}

#[test]
fn the_switches_are_saved_and_default_off() {
    let baked = AnimatorComponent {
        bake_rotation_into_pose: true,
        bake_position_xz_into_pose: true,
        ..Default::default()
    };
    let text = serde_json::to_string(&baked).unwrap();
    let back: AnimatorComponent = serde_json::from_str(&text).unwrap();
    assert!(
        back.bake_rotation_into_pose && back.bake_position_xz_into_pose,
        "{text}"
    );
    let plain = serde_json::to_string(&AnimatorComponent::default()).unwrap();
    assert!(!plain.contains("bake"), "off is not written: {plain}");
}

#[test]
fn with_everything_baked_into_the_pose_an_agent_moves_itself() {
    let (mut baked, guard) = agent_scene(None);
    let mut a = baked.world.animator_mut(guard).unwrap();
    (a.bake_rotation_into_pose, a.bake_position_xz_into_pose) = (true, true);
    drop(a);
    let (end, _) = play(baked, guard)[89];
    assert!(end.x < -3.0, "nothing to take: the agent walks: {end}");
}

#[test]
fn with_the_travel_baked_into_the_pose_an_agent_walks_itself() {
    let (mut baked, guard) = agent_scene(None);
    baked
        .world
        .animator_mut(guard)
        .unwrap()
        .bake_position_xz_into_pose = true;
    let (end, _) = play(baked, guard)[89];
    assert!(end.x < -3.0, "no travel to take: the agent walks: {end}");
}
