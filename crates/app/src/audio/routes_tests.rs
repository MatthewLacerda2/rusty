use std::sync::Arc;

use glam::Vec3;

use crate::GameWorld;
use rusty_acoustics::{Face, Gate, Opening, Point, SoundPaths, Zone};
use rusty_components::{AudioPortalComponent, AudioSourceComponent, ColliderComponent};
use rusty_components::{CameraComponent, ColliderShape};
use rusty_scene::Scene;

/// The rooms either side of a wall at x = 10 whose only doorway is at z = 1.
fn paths() -> SoundPaths {
    let gate = Some(Gate {
        opening: 0,
        spot: 0,
    });
    let door = Vec3::new(10.0, 1.0, 1.0);
    let room = |x: f32| {
        let mut zone = Zone {
            min: Vec3::new(x, 0.0, 0.0),
            max: Vec3::new(x + 10.0, 4.0, 10.0),
            points: vec![
                Point {
                    at: Vec3::new(x + 5.0, 1.0, 5.0),
                    gate: None,
                },
                Point { at: door, gate },
            ],
            ..Zone::default()
        };
        zone.links = zone.link(0, 1).into_iter().collect();
        zone
    };
    SoundPaths {
        zones: vec![room(0.0), room(10.0)],
        openings: vec![Opening {
            zones: [0, 1],
            width: 2.0,
            // One flat face across the wall at x = 10, as wide as the doorway (z 0 to 2).
            faces: vec![Face {
                min: Vec3::new(10.0, 0.0, 0.0),
                max: Vec3::new(10.0, 2.0, 2.0),
                way: Vec3::new(10.0, 0.0, 0.0),
            }],
            spots: vec![door],
        }],
        ..SoundPaths::default()
    }
}

pub(super) fn scene(door_open: bool) -> (Scene, u32) {
    let mut scene = Scene::new();
    let wall = scene.add_entity("Wall".to_string());
    scene.world.set_static(wall, true);
    scene.world.transform_mut(wall).unwrap().position = Vec3::new(10.0, 2.0, 6.0);
    let size = Vec3::new(0.4, 4.0, 8.0);
    let collider = ColliderComponent {
        shape: ColliderShape::Box { size },
        ..rusty_edit::authoring::default_collider()
    };
    scene.world.set_collider(wall, Some(collider));
    let radio = scene.add_entity("Radio".to_string());
    scene.world.transform_mut(radio).unwrap().position = Vec3::new(15.0, 1.0, 5.0);
    let source = AudioSourceComponent {
        clip: "loop.ogg".to_string(),
        looping: true,
        play_on_start: true,
        spatial_blend: 1.0,
        final_distance: 50.0,
        ..Default::default()
    };
    scene.world.set_audio(radio, Some(source));
    let camera = scene.add_entity("Camera".to_string());
    (scene.world).set_camera(camera, Some(CameraComponent::default()));
    scene.world.transform_mut(camera).unwrap().position = Vec3::new(5.0, 1.0, 5.0);
    let door = scene.add_entity("Door".to_string());
    scene.world.transform_mut(door).unwrap().position = Vec3::new(10.0, 0.0, 1.0);
    let portal = AudioPortalComponent {
        open: door_open,
        size: Vec3::new(1.0, 4.0, 3.0),
        ..Default::default()
    };
    scene.world.set_audio_portal(door, Some(portal));
    scene.sound_paths = Some(Arc::new(paths()));
    scene.sound_propagation = Some(rusty_audio::Propagation::Paths);
    (scene, door)
}

pub(super) fn playing(scene: Scene) -> GameWorld {
    let scene = std::rc::Rc::new(std::cell::RefCell::new(scene));
    let nav = rusty_navigation::NavigationGraph::new(-1.0, 1.0, -1.0, 1.0, 1.0);
    let nav = std::rc::Rc::new(std::cell::RefCell::new(nav));
    let mut world = GameWorld::new(scene, Default::default(), nav, Default::default());
    world.set_playing(true);
    world
}

pub(super) fn routes(world: &GameWorld) -> usize {
    world.resources.audio.borrow().live_routes().len()
}

#[test]
fn a_source_that_plays_on_start_has_its_route_from_the_first_tick() {
    let mut world = playing(scene(true).0);
    world.tick(1.0 / 60.0);
    assert_eq!(routes(&world), 1);
    let mix = (world.resources.audio.borrow().voice_mix(2)).unwrap();
    assert!(mix.gain > 0.35 + 0.1, "the wall's and the route's: {mix:?}");
}

/// How many routes are heard after the first tick.
fn routed(scene: Scene) -> usize {
    let mut world = playing(scene);
    world.tick(1.0 / 60.0);
    routes(&world)
}

#[test]
fn a_static_prop_with_a_collider_of_its_own_is_heard_along_its_route() {
    let collider = ColliderComponent {
        shape: ColliderShape::Box { size: Vec3::ONE },
        ..rusty_edit::authoring::default_collider()
    };
    for on_parent in [false, true] {
        let (mut scene, _) = scene(true);
        let radio = scene.find_entity_by_name("Radio").unwrap();
        let mut body = radio;
        if on_parent {
            body = scene.add_entity("Body".to_string());
            scene.world.transform_mut(radio).unwrap().position = Vec3::ZERO;
            scene.set_parent(radio, Some(body)).unwrap();
        }
        // Off the room's own point, so every ray to it meets its collider.
        scene.world.transform_mut(body).unwrap().position = Vec3::new(17.0, 1.0, 7.0);
        scene.world.set_static(body, true);
        scene.world.set_collider(body, Some(collider.clone()));
        assert_eq!(routed(scene), 1, "on its parent: {on_parent}");
    }
}

#[test]
fn a_sound_on_a_static_face_is_heard_along_its_route() {
    for off in [-1.0e-4, 0.0, 1.0e-4] {
        let (mut scene, _) = scene(true);
        let radio = scene.find_entity_by_name("Radio").unwrap();
        let face = Vec3::new(10.2 + off, 1.0, 6.0);
        scene.world.transform_mut(radio).unwrap().position = face;
        assert_eq!(routed(scene), 1, "{off} off the wall's far face");
    }
}
