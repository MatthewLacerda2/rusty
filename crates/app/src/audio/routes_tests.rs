use std::sync::Arc;

use glam::Vec3;

use crate::GameWorld;
use rusty_acoustics::{Gate, Opening, Point, SoundPaths, Zone};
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
            spots: vec![door],
        }],
        ..SoundPaths::default()
    }
}

fn scene(door_open: bool) -> (Scene, u32) {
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
    (scene, door)
}

fn playing(scene: Scene) -> GameWorld {
    let scene = std::rc::Rc::new(std::cell::RefCell::new(scene));
    let nav = rusty_navigation::NavigationGraph::new(-1.0, 1.0, -1.0, 1.0, 1.0);
    let nav = std::rc::Rc::new(std::cell::RefCell::new(nav));
    let mut world = GameWorld::new(scene, Default::default(), nav, Default::default());
    world.set_playing(true);
    world
}

fn routes(world: &GameWorld) -> usize {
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

#[test]
fn a_portal_shuts_the_route_until_its_entity_is_inactive() {
    let (scene, door) = scene(false);
    let mut world = playing(scene);
    for (active, routed) in [(true, 0), (false, 1), (true, 0)] {
        world.scene().borrow_mut().world.set_active(door, active);
        for _ in 0..3 {
            world.tick(1.0 / 60.0);
        }
        assert_eq!(routes(&world), routed, "portal active: {active}");
    }
}
