//! What a wall lets through by its thickness and material, against the live physics world.

use std::cell::RefCell;
use std::rc::Rc;

use glam::Vec3;

use crate::GameWorld;
use rusty_audio::{OcclusionSettings, VoiceMix};
use rusty_components::{AudioSourceComponent, ColliderComponent, ColliderShape};
use rusty_core::input::InputState;
use rusty_navigation::NavigationGraph;
use rusty_scene::Scene;
use rusty_script::scripting::ConsoleLogs;

/// Where it stands, its size and its blocking.
type Wall = (Vec3, Vec3, f32);

fn wall(z: f32, thick: f32, blocking: f32) -> Wall {
    (Vec3::Z * z, Vec3::new(40.0, 10.0, thick), blocking)
}

/// A source 10 m ahead of the listener with `walls` about, and its entity.
fn level(walls: &[Wall], per_metre: f32) -> (GameWorld, u32) {
    let mut scene = Scene::new();
    for &(at, size, blocking) in walls {
        let id = scene.add_entity("Wall".to_string());
        scene.world.set_static(id, true);
        scene.world.transform_mut(id).unwrap().position = at;
        let mut collider = ColliderComponent {
            shape: ColliderShape::Box { size },
            ..rusty_edit::authoring::default_collider()
        };
        collider.material.sound_blocking = blocking;
        scene.world.set_collider(id, Some(collider));
    }
    let speaker = scene.add_entity("Speaker".to_string());
    scene.world.transform_mut(speaker).unwrap().position = Vec3::Z * 10.0;
    let source = AudioSourceComponent {
        clip: "loop.ogg".to_string(),
        looping: true,
        play_on_start: true,
        spatial_blend: 1.0,
        initial_distance: 20.0,
        final_distance: 50.0,
        ..Default::default()
    };
    scene.world.set_audio(speaker, Some(source));
    let scene = Rc::new(RefCell::new(scene));
    let input = Rc::new(RefCell::new(InputState::new()));
    let nav = NavigationGraph::new(-5.0, 5.0, -5.0, 5.0, 1.0);
    let console = Rc::new(RefCell::new(ConsoleLogs::new()));
    let world = GameWorld::new(scene, input, Rc::new(RefCell::new(nav)), console);
    world.resources.camera.borrow_mut().position = Vec3::ZERO;
    let settings = OcclusionSettings {
        loss_per_metre: per_metre,
        ..Default::default()
    };
    (world.resources.audio.borrow_mut()).set_occlusion_settings(settings);
    (world, speaker)
}

fn mix(world: &mut GameWorld, id: u32, ticks: usize) -> VoiceMix {
    for _ in 0..ticks {
        world.tick(1.0 / 60.0);
        world.push_audio(1.0 / 60.0);
    }
    world.resources.audio.borrow().voice_mix(id).unwrap()
}

fn heard(walls: &[Wall], per_metre: f32) -> VoiceMix {
    let (mut world, id) = level(walls, per_metre);
    world.set_playing(true);
    mix(&mut world, id, 30)
}

#[test]
fn thickness_and_material_each_set_the_level() {
    let (thin, thick) = (
        heard(&[wall(5.0, 0.05, 1.0)], 12.0),
        heard(&[wall(5.0, 1.0, 1.0)], 12.0),
    );
    let db = |m: VoiceMix| -20.0 * m.gain.log10();
    assert!((db(thin) - 9.12 - 0.6).abs() < 0.05, "{thin:?}");
    assert!((db(thick) - 9.12 - 12.0).abs() < 0.05, "{thick:?}");
    assert!(thin.low_pass > 1.5 * thick.low_pass);
    let wood = heard(&[wall(5.0, 0.05, 0.5)], 12.0);
    assert!((db(wood) - 4.86).abs() < 0.05, "{wood:?}");
    assert_eq!(heard(&[wall(5.0, 0.05, 0.0)], 12.0).gain, 1.0, "a curtain");
}

#[test]
fn with_no_loss_a_metre_every_thickness_is_the_old_muffle() {
    for thick in [0.05, 1.0, 4.0] {
        let m = heard(&[wall(5.0, thick, 1.0)], 0.0);
        assert!((m.gain - 0.35).abs() < 1e-4, "{thick}: {m:?}");
        assert!((m.low_pass - 800.0).abs() < 0.5, "{thick}: {m:?}");
    }
}

#[test]
fn a_wall_built_of_pieces_sounds_as_the_whole() {
    let whole = heard(&[wall(5.0, 1.0, 1.0)], 12.0);
    let layers = heard(&[wall(4.75, 0.5, 1.0), wall(5.25, 0.5, 1.0)], 12.0);
    let overlap = heard(&[wall(4.8, 0.6, 1.0), wall(5.2, 0.6, 1.0)], 12.0);
    for m in [layers, overlap] {
        assert!((m.gain / whole.gain - 1.0).abs() < 0.01, "{m:?} {whole:?}");
    }
}

#[test]
fn a_wall_the_listener_stands_in_is_looked_past_and_the_next_one_is_not() {
    let (own, other) = (wall(0.0, 2.0, 1.0), wall(5.0, 0.05, 1.0));
    assert_eq!(heard(&[own], 12.0).gain, 1.0);
    let both = heard(&[own, other], 12.0);
    assert_eq!(both.gain, heard(&[other], 12.0).gain);
}

#[test]
fn a_door_of_another_material_glides_the_same_in_every_run() {
    let run = || {
        let (mut world, id) = level(&[wall(5.0, 0.1, 0.25)], 12.0);
        world.set_playing(true);
        let mut trace = vec![mix(&mut world, id, 20)];
        let scene = world.scene();
        let door = scene.borrow().world.ids_with_collider()[0];
        let concrete = rusty_edit::authoring::default_collider().material;
        scene
            .borrow_mut()
            .world
            .collider_mut(door)
            .unwrap()
            .material = concrete;
        trace.extend((0..30).map(|_| mix(&mut world, id, 1)));
        trace
    };
    let trace = run();
    let steps = trace.windows(2).map(|w| w[0].gain - w[1].gain);
    assert!(
        steps.clone().all(|s| (-1e-5..0.08).contains(&s)),
        "{trace:?}"
    );
    assert!(trace[0].gain > 2.0 * trace[30].gain, "{trace:?}");
    assert_eq!(trace, run());
}
