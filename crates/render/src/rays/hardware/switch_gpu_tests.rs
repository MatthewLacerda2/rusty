use glam::Vec3;

use super::gpu_tests::{apart, both, eyes, faces, renderer};
use super::FAIL;
use crate::rays::probe::trace_tops;
use crate::rays::trace_gpu_tests::level_with;
use rusty_scene::create::{create_entity, Primitive};
use rusty_scene::Scene;

#[test]
fn gpu_switching_the_hardware_off_and_on_traces_the_same_scene_through_each() {
    let Some(mut r) = renderer() else {
        return;
    };
    let mut scene = level_with(true);
    let rays = eyes(500);
    for _ in 0..2 {
        assert!(apart(&both(&mut r, &scene, &rays)) <= 2);
        let mover = scene.world.ids_with_mesh()[8];
        scene.world.transform_mut(mover).unwrap().position += Vec3::Y * 0.5;
        let fixed = scene.world.ids_with_mesh()[2];
        scene.world.transform_mut(fixed).unwrap().position += Vec3::Y * 0.5;
    }
    assert_eq!(r.ray_trees_in_hardware(), 1);
}

#[test]
fn gpu_a_failure_walks_in_the_shader_from_then_on_and_is_said_once() {
    let Some(mut r) = renderer() else {
        return;
    };
    let rays = eyes(500);
    let said = || {
        let logged = rusty_test_support::logs::take();
        let about = |m: &&String| m.contains("ray tracing structures");
        logged.iter().filter(about).count()
    };
    let mut scene = level_with(true);
    r.extract_scene(&scene);
    let before = trace_tops(&mut r, &scene, &rays, true);
    rusty_test_support::logs::init();
    rusty_test_support::logs::take();
    FAIL.set(true);
    let mover = scene.world.ids_with_mesh()[8];
    scene.world.transform_mut(mover).unwrap().position += Vec3::Y * 1e-6;
    r.extract_scene(&scene);
    let after = trace_tops(&mut r, &scene, &rays, true);
    FAIL.set(false);
    assert_eq!(r.ray_trees_in_hardware(), 0, "the tree in hand fell back");
    assert_eq!(said(), 1);
    assert!(apart(&[before, after]) <= 2, "with the same hits");
    let other = faces();
    r.extract_scene(&other);
    trace_tops(&mut r, &other, &rays, true);
    assert_eq!(r.ray_trees_in_hardware(), 0, "and so does the next scene's");
    assert_eq!(said(), 0, "said once");
}

#[test]
fn gpu_an_empty_scene_misses_and_takes_its_first_object_in_place() {
    let Some(mut r) = renderer() else {
        return;
    };
    let mut scene = Scene::new();
    scene.skybox_path = String::new();
    let down = vec![(Vec3::Y * 5.0, Vec3::NEG_Y, 10.0)];
    let hits = both(&mut r, &scene, &down);
    assert!(hits.iter().all(|h| h[0] == (None, false)), "{hits:?}");
    create_entity(&mut scene, "Mover", Some(Primitive::Box));
    let hits = both(&mut r, &scene, &down);
    assert!(hits.iter().all(|h| h[0].1), "{hits:?}");
}
