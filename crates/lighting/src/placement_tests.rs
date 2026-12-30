use glam::Vec3;

use super::test_level::plan_static;
use super::{static_scene_aabb, ReflectionPlacement, EYE_HEIGHT};
use rusty_components::{ColliderComponent, ColliderShape};
use rusty_scene::Scene;

fn add_static_box(scene: &mut Scene, name: &str, pos: Vec3, size: Vec3) {
    let id = scene.add_entity(name.to_string());
    scene.world.set_static(id, true);
    if let Some(mut t) = scene.world.transform_mut(id) {
        t.position = pos;
    }
    scene.world.set_collider(
        id,
        Some(ColliderComponent {
            shape: ColliderShape::Box { size },
            ..rusty_scene::create::default_collider()
        }),
    );
}

fn room_scene() -> Scene {
    let mut scene = Scene::new();
    add_static_box(
        &mut scene,
        "Floor",
        Vec3::new(0.0, 0.0, 0.0),
        Vec3::new(20.0, 6.0, 20.0),
    );
    scene
}

#[test]
fn aabb_of_known_box_is_sensible() {
    let scene = room_scene();
    let (min, max) = static_scene_aabb(&scene).expect("static box bounds");
    assert!((min - Vec3::new(-10.0, -3.0, -10.0)).length() < 1e-4);
    assert!((max - Vec3::new(10.0, 3.0, 10.0)).length() < 1e-4);
}

#[test]
fn aabb_none_when_no_static_collider() {
    let scene = Scene::new();
    assert!(static_scene_aabb(&scene).is_none());
}

#[test]
fn an_open_floor_is_one_probe_without_box_projection() {
    let scene = room_scene();
    let plans = plan_static(&scene, &placement());
    assert_eq!(plans.len(), 1, "{plans:?}");
    let p = plans[0];
    assert!(!p.box_projection);
    let size = p.box_max - p.box_min;
    assert!(size.x >= 20.0 && size.z >= 20.0, "the whole floor: {p:?}");
    assert!((p.position.y - (3.0 + EYE_HEIGHT)).abs() < 1e-5);
    assert!(p.box_min.y <= 3.0 && p.box_max.y >= p.position.y, "{p:?}");
}

#[test]
fn reflection_plan_empty_without_static_geometry() {
    let scene = Scene::new();
    assert!(plan_static(&scene, &placement()).is_empty());
}

fn placement() -> ReflectionPlacement {
    ReflectionPlacement::default()
}

#[test]
fn placement_is_deterministic() {
    let a = room_scene();
    let b = room_scene();
    assert_eq!(plan_static(&a, &placement()), plan_static(&b, &placement()));
}
