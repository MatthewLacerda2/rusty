use std::cell::RefCell;
use std::rc::Rc;

use glam::Vec3;

use crate::GameWorld;
use rusty_components::{AudioSourceComponent, CharacterControllerComponent};
use rusty_components::{ColliderComponent, ColliderShape};
use rusty_core::input::InputState;
use rusty_navigation::NavigationGraph;
use rusty_scene::Scene;
use rusty_script::scripting::ConsoleLogs;

const DT: f32 = 1.0 / 60.0;

fn walled_with(parented: bool) -> (GameWorld, u32) {
    let mut scene = Scene::new();
    let wall = scene.add_entity("Wall".to_string());
    scene.world.set_static(wall, true);
    scene.world.transform_mut(wall).unwrap().position = Vec3::new(0.0, 0.0, 5.0);
    let collider = ColliderComponent {
        shape: ColliderShape::Box {
            size: Vec3::new(20.0, 10.0, 1.0),
        },
        ..rusty_edit::authoring::default_collider()
    };
    scene.world.set_collider(wall, Some(collider));
    let speaker = scene.add_entity("Speaker".to_string());
    let placed = if parented {
        let pivot = scene.add_entity("Pivot".to_string());
        scene.set_parent(speaker, Some(pivot)).unwrap();
        pivot
    } else {
        speaker
    };
    scene.world.transform_mut(placed).unwrap().position = Vec3::new(0.0, 0.0, 10.0);
    let source = AudioSourceComponent {
        clip: "loop.ogg".to_string(),
        looping: true,
        play_on_start: true,
        spatial_blend: 1.0,
        final_distance: 50.0,
        ..Default::default()
    };
    scene.world.set_audio(speaker, Some(source));
    let scene = Rc::new(RefCell::new(scene));
    let input = Rc::new(RefCell::new(InputState::new()));
    let nav = NavigationGraph::new(-5.0, 5.0, -5.0, 5.0, 1.0);
    let console = Rc::new(RefCell::new(ConsoleLogs::new()));
    let mut world = GameWorld::new(scene, input, Rc::new(RefCell::new(nav)), console);
    world.resources.camera.borrow_mut().position = Vec3::ZERO;
    world.set_playing(true);
    (world, wall)
}

fn walled() -> (GameWorld, u32) {
    walled_with(false)
}

fn run(world: &mut GameWorld, frames: usize) -> Vec<f32> {
    (0..frames)
        .map(|_| {
            world.tick(DT);
            world.resources.audio.borrow().source_occlusion(2)
        })
        .collect()
}

#[test]
fn a_wall_occludes_and_removing_it_clears_after_smoothing() {
    let (mut world, wall) = walled();
    let walled_in = run(&mut world, 3);
    assert_eq!(*walled_in.last().unwrap(), 1.0, "{walled_in:?}");
    world.scene().borrow_mut().world.set_active(wall, false);
    let clearing = run(&mut world, 30);
    assert!(clearing[2] > 0.0, "smoothed, not snapped: {clearing:?}");
    assert_eq!(*clearing.last().unwrap(), 0.0, "{clearing:?}");
}

#[test]
fn a_character_with_no_collider_muffles_as_a_wall_does() {
    let (mut world, wall) = walled();
    {
        let scene = world.scene();
        let mut scene = scene.borrow_mut();
        scene.world.set_collider(wall, None);
        let body = CharacterControllerComponent {
            radius: 0.4,
            height: 1.8,
            ..Default::default()
        };
        scene.world.set_character_controller(wall, Some(body));
    }
    assert_eq!(run(&mut world, 30).last(), Some(&1.0));
    let heard = world.resources.audio.borrow().voice_mix(2).unwrap();
    assert!(heard.low_pass < 700.0, "its metres count too: {heard:?}");
}

#[test]
fn a_parented_source_is_occluded_at_its_world_position() {
    let (mut world, _) = walled_with(true);
    let walled_in = run(&mut world, 3);
    assert_eq!(*walled_in.last().unwrap(), 1.0, "{walled_in:?}");
}

#[test]
fn the_factor_is_identical_across_two_headless_runs() {
    let trace = || {
        let (mut world, wall) = walled();
        let mut trace = run(&mut world, 10);
        world.scene().borrow_mut().world.set_active(wall, false);
        trace.extend(run(&mut world, 20));
        trace
    };
    assert_eq!(trace(), trace());
}

#[test]
fn a_sources_own_collider_and_its_parents_are_looked_past() {
    for on_parent in [false, true] {
        let (mut world, wall) = walled();
        let scene = world.scene();
        if on_parent {
            scene.borrow_mut().set_parent(2, Some(wall)).unwrap();
        } else {
            let body = rusty_edit::authoring::default_collider();
            let mut scene = scene.borrow_mut();
            scene.world.set_collider(2, Some(body));
            scene.world.set_active(wall, false);
        }
        let heard = run(&mut world, 30);
        assert_eq!(heard.last(), Some(&0.0), "on its parent: {on_parent}");
    }
}
