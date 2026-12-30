use glam::Vec3;

use super::test_level::{block, plan_static, roof};
use super::ReflectionPlacement;
use rusty_scene::lighting::floor::{FloorGrid, MAX_FLOOR_CELLS};
use rusty_scene::Scene;

fn floor() -> Scene {
    let mut scene = Scene::new();
    block(
        &mut scene,
        Vec3::new(-10.0, -0.2, -10.0),
        Vec3::new(10.0, 0.0, 10.0),
    );
    roof(&mut scene, (-10.0, -10.0), (10.0, 10.0), 4.0);
    scene
}

#[test]
fn a_huge_level_is_rasterized_at_a_coarser_cell() {
    let mut scene = Scene::new();
    let half = 5000.0;
    block(
        &mut scene,
        Vec3::new(-half, -0.2, -half),
        Vec3::new(half, 0.0, half),
    );
    let grid = FloorGrid::from_static(&scene, 0.5).unwrap();
    assert!(grid.width * grid.depth <= MAX_FLOOR_CELLS);
    assert!(grid.cell > 0.5);
}

#[test]
fn a_trigger_is_not_a_wall() {
    let params = ReflectionPlacement::default();
    let walled = |trigger: bool| {
        let mut scene = floor();
        block(
            &mut scene,
            Vec3::new(-0.2, 0.0, -10.0),
            Vec3::new(0.2, 4.0, 10.0),
        );
        let id = *scene.world.ids_with_collider().last().unwrap();
        scene.world.collider_mut(id).unwrap().is_trigger = trigger;
        plan_static(&scene, &params)
    };
    let open = plan_static(&floor(), &params);
    assert_eq!(walled(true), open);
    assert_ne!(walled(false), open, "a solid wall splits the floor");
}
