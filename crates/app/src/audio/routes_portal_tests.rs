use super::audio_routes_tests::{playing, routes, scene};
use crate::GameWorld;

fn place(world: &GameWorld, id: u32, x: f32) {
    let scene = world.scene();
    let mut scene = scene.borrow_mut();
    scene.world.transform_mut(id).unwrap().position.x = x;
}

#[test]
fn a_portal_switched_off_and_on_shuts_the_doorway_it_was_first_in() {
    let (scene, door) = scene(false);
    let mut world = playing(scene);
    for (active, x, routed) in [(true, 10.0, 0), (false, 4.0, 1), (true, 4.0, 0)] {
        place(&world, door, x);
        world.scene().borrow_mut().world.set_active(door, active);
        for _ in 0..3 {
            world.tick(1.0 / 60.0);
        }
        assert_eq!(routes(&world), routed, "portal active: {active}");
    }
}

#[test]
fn a_portal_is_placed_as_play_starts_with_no_paths_loaded_yet() {
    let (mut scene, door) = scene(false);
    let paths = scene.sound_paths.take();
    let mut world = playing(scene);
    world.tick(1.0 / 60.0);
    place(&world, door, 4.0);
    world.scene().borrow_mut().sound_paths = paths;
    for _ in 0..3 {
        world.tick(1.0 / 60.0);
    }
    assert_eq!(routes(&world), 0, "the leaf swung, the doorway did not");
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
