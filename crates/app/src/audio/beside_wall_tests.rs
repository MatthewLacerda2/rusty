//! A source beside a wall, at the ear, or on the wall's own face, heard against the
//! live physics world: the mix `Audio.GetSpatial` reads.

use std::cell::RefCell;
use std::f32::consts::FRAC_PI_2;
use std::rc::Rc;

use glam::{Quat, Vec3};

use crate::GameWorld;
use rusty_audio::spatial::Listener;
use rusty_audio::VoiceInfo;
use rusty_components::{AudioSourceComponent, ColliderComponent, ColliderShape};
use rusty_core::input::InputState;
use rusty_navigation::NavigationGraph;
use rusty_scene::Scene;
use rusty_script::scripting::ConsoleLogs;

/// The listener, just short of the end of a wall whose near face is at `z = 0.3`.
const EAR: Vec3 = Vec3::new(49.8, 0.0, 0.0);

/// The source at `at` after 20 ticks, heard from `ear` turned `yaw` about +Y.
fn heard(ear: Vec3, at: Vec3, yaw: f32) -> VoiceInfo {
    let mut scene = Scene::new();
    let wall = scene.add_entity("Wall".to_string());
    scene.world.set_static(wall, true);
    scene.world.transform_mut(wall).unwrap().position = Vec3::new(0.0, 0.0, 0.4);
    let collider = ColliderComponent {
        shape: ColliderShape::Box {
            size: Vec3::new(100.0, 10.0, 0.2),
        },
        ..rusty_edit::authoring::default_collider()
    };
    scene.world.set_collider(wall, Some(collider));
    let id = scene.add_entity("Speaker".to_string());
    scene.world.transform_mut(id).unwrap().position = at;
    let source = AudioSourceComponent {
        clip: "loop.ogg".to_string(),
        looping: true,
        play_on_start: true,
        spatial_blend: 1.0,
        initial_distance: 1.0,
        final_distance: 16.0,
        ..Default::default()
    };
    scene.world.set_audio(id, Some(source.clone()));
    let scene = Rc::new(RefCell::new(scene));
    let input = Rc::new(RefCell::new(InputState::new()));
    let nav = NavigationGraph::new(-5.0, 5.0, -5.0, 5.0, 1.0);
    let console = Rc::new(RefCell::new(ConsoleLogs::new()));
    let mut world = GameWorld::new(scene, input, Rc::new(RefCell::new(nav)), console);
    world.resources.camera.borrow_mut().position = ear;
    world.set_playing(true);
    for _ in 0..20 {
        world.tick(1.0 / 60.0);
    }
    let listener = Listener::from_transform(ear, Quat::from_rotation_y(yaw));
    let audio = world.resources.audio.borrow();
    audio.voice_info(id, &source, at, &listener)
}

#[track_caller]
fn assert_clear_and_centred(info: VoiceInfo) {
    assert_eq!(info.occlusion, 0.0, "{info:?}");
    assert!((info.spatial.gain - 1.0).abs() < 1e-6, "{info:?}");
    assert!(info.spatial.pan.abs() < 0.01, "{info:?}");
}

#[test]
fn a_shot_at_the_ear_beside_a_wall_is_clear_and_centred_at_every_yaw() {
    for yaw in [0.0, FRAC_PI_2, -FRAC_PI_2] {
        assert_clear_and_centred(heard(EAR, EAR, yaw));
        assert_clear_and_centred(heard(EAR, EAR + Vec3::X * 0.001, yaw));
    }
}

#[test]
fn a_shot_a_millimetre_off_the_ear_in_open_air_is_centred_at_every_yaw() {
    let ear = Vec3::new(0.0, 0.0, -20.0);
    for yaw in [0.0, FRAC_PI_2, -FRAC_PI_2] {
        assert_clear_and_centred(heard(ear, ear + Vec3::X * 0.001, yaw));
    }
}

#[test]
fn an_impact_on_the_face_of_a_wall_is_not_muffled_by_that_wall() {
    let ear = Vec3::new(0.0, 0.0, -1.7);
    // Head on, and struck at a slant.
    for x in [0.0, 3.0] {
        let info = heard(ear, Vec3::new(x, 0.0, 0.3), 0.0);
        assert_eq!(info.occlusion, 0.0, "x = {x}: {info:?}");
    }
}

#[test]
fn an_impact_far_along_a_wall_is_not_muffled_by_that_wall() {
    // (metres the ear is off the face, metres along the wall)
    for (off, along) in [(0.5, 15.0), (0.4, 12.0), (1.0, 30.0)] {
        let ear = Vec3::new(0.0, 0.0, 0.3 - off);
        let info = heard(ear, Vec3::new(along, 0.0, 0.3), 0.0);
        assert_eq!(info.occlusion, 0.0, "{off} off, {along} along: {info:?}");
    }
}

#[test]
fn a_source_in_plain_sight_beside_a_wall_is_clear() {
    let info = heard(Vec3::new(0.0, 0.0, -1.7), Vec3::new(1.0, 0.0, 0.1), 0.0);
    assert_eq!(info.occlusion, 0.0, "{info:?}");
}

#[test]
fn a_source_wholly_behind_a_wall_stays_muffled() {
    let ear = Vec3::new(0.0, 0.0, -1.7);
    // Against the far face, and well past it.
    for z in [0.55, 3.0] {
        let info = heard(ear, Vec3::new(0.0, 0.0, z), 0.0);
        assert_eq!(info.occlusion, 1.0, "z = {z}: {info:?}");
    }
}
