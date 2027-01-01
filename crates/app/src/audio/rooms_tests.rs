use std::cell::RefCell;
use std::rc::Rc;

use glam::Vec3;

use crate::GameWorld;
use rusty_acoustics::{BakedFrom, Echo, Point, SoundPaths, Zone};
use rusty_audio::ReverbState;
use rusty_components::{ReverbParams, ReverbZoneComponent};
use rusty_navigation::test_support::add_box;
use rusty_navigation::NavigationGraph;
use rusty_scene::Scene;

const LOW: f32 = 4.0;
const HIGH: f32 = 12.0;

fn ring(length: f32) -> ReverbParams {
    ReverbParams::of_room(length, 0.25)
}

fn echo(length: f32) -> Echo {
    let absorption = 0.25;
    Echo { length, absorption }
}

/// Two zones under one another about the origin, their boxes overlapping, and a floor between.
fn level() -> (Scene, u32) {
    let mut scene = Scene::new();
    let side = Vec3::new(10.0, 0.0, 10.0);
    let floor = add_box(&mut scene, Vec3::Y * 2.9 - side, Vec3::Y * 3.1 + side);
    let zone = |y: f32, length: f32| Zone {
        min: Vec3::splat(-10.0),
        max: Vec3::splat(10.0),
        echo: echo(length),
        points: vec![Point {
            at: Vec3::Y * y,
            gate: None,
        }],
        ..Zone::default()
    };
    scene.put_baked_sound_paths(Some(SoundPaths {
        from: BakedFrom::default(),
        zones: vec![zone(1.5, LOW), zone(3.5, HIGH)],
        openings: Vec::new(),
    }));
    (scene, floor)
}

fn play(scene: Scene) -> GameWorld {
    let nav = Rc::new(RefCell::new(NavigationGraph::new(
        -5.0, 5.0, -5.0, 5.0, 1.0,
    )));
    let scene = Rc::new(RefCell::new(scene));
    let mut world = GameWorld::new(scene, Rc::default(), nav, Rc::default());
    world.set_playing(true);
    world
}

fn hear_at(world: &mut GameWorld, at: Vec3) -> ReverbState {
    world.resources.camera.borrow_mut().position = at;
    world.tick(1.0 / 60.0);
    heard_by(world)
}

fn heard_by(world: &GameWorld) -> ReverbState {
    world.resources.audio.borrow().reverb_state()
}

fn under() -> Vec3 {
    Vec3::new(0.0, 2.7, 0.5)
}

#[test]
fn a_static_floor_hides_the_zone_above_and_what_moves_or_passes_sound_does_not() {
    let (scene, _) = level();
    let mut world = play(scene);
    // The point over the floor is the nearer.
    assert_eq!(hear_at(&mut world, under()).params, ring(LOW));
    let over = hear_at(&mut world, Vec3::new(0.0, 4.0, 0.5));
    assert_eq!((over.params, over.room, over.zones), (ring(HIGH), 1.0, 0));
    assert_eq!(hear_at(&mut world, Vec3::Y * 30.0), ReverbState::DRY);
    let (mut scene, floor) = level();
    scene.world.set_static(floor, false);
    assert_eq!(hear_at(&mut play(scene), under()).params, ring(HIGH));
    let (mut scene, floor) = level();
    (scene.world.collider_mut(floor).unwrap().material).sound_blocking = 0.0;
    assert_eq!(hear_at(&mut play(scene), under()).params, ring(HIGH));
}

#[test]
fn the_setting_off_or_a_placed_zone_silences_the_room_and_stop_dries_it() {
    let (scene, _) = level();
    let mut world = play(scene);
    assert_eq!(hear_at(&mut world, under()).room, 1.0);
    world.scene().borrow_mut().room_reverb = false;
    assert_eq!(hear_at(&mut world, under()), ReverbState::DRY);
    world.scene().borrow_mut().room_reverb = true;
    let placed = ReverbZoneComponent::default();
    let id = world.scene().borrow_mut().add_entity("Placed".into());
    (world.scene().borrow_mut().world).set_reverb_zone(id, Some(placed.clone()));
    let heard = hear_at(&mut world, under());
    assert_eq!((heard.params, heard.room), (placed.params, 0.0));
    world.set_playing(false);
    world.tick(1.0 / 60.0);
    assert_eq!(heard_by(&world), ReverbState::DRY);
    world.set_playing(true);
    assert_eq!(hear_at(&mut world, under()).params, ring(LOW), "Play again");
}

#[test]
fn a_loaded_piece_rings_in_play_and_no_more_once_it_leaves() {
    let piece = rusty_test_support::temp::lua_path("room_reverb.scene");
    rusty_edit::save_to_file(&level().0, &piece).unwrap();
    let mut world = play(Scene::new());
    assert_eq!(hear_at(&mut world, under()), ReverbState::DRY);
    let handle = {
        let scene = world.scene();
        let mut scene = scene.borrow_mut();
        rusty_edit::scenes::load_additive(&mut scene, None, &piece).unwrap();
        scene.loaded.handle_of(&piece).unwrap()
    };
    assert_eq!(hear_at(&mut world, under()).params, ring(LOW));
    (world.scene().borrow_mut()).unload_scene(handle).unwrap();
    assert_eq!(hear_at(&mut world, under()), ReverbState::DRY);
}

#[test]
fn a_shifted_origin_leaves_the_room_where_it_was_baked() {
    let (mut scene, floor) = level();
    let far = Vec3::new(30_000.0, 0.0, 0.0);
    scene.world.transform_mut(floor).unwrap().position += far;
    let mut paths = (**scene.sound_paths.as_ref().unwrap()).clone();
    for z in &mut paths.zones {
        (z.min, z.max) = (z.min + far, z.max + far);
        z.points.iter_mut().for_each(|p| p.at += far);
    }
    scene.put_baked_sound_paths(Some(paths));
    let eye = scene.add_entity("Camera".into());
    scene.world.set_camera(eye, Some(Default::default()));
    scene.world.transform_mut(eye).unwrap().position = far + under();
    let mut world = play(scene);
    let mut settings = world.resources.application.borrow().settings();
    settings.floating_origin.enabled = true;
    (world.resources.application.borrow_mut()).run_with(settings);
    for _ in 0..4 {
        world.tick(1.0 / 60.0);
        assert_eq!(heard_by(&world).params, ring(LOW));
    }
    assert!(!world.scene().borrow().loaded.origin.is_zero());
}
