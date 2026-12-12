use super::super::super::test_support::{add_box, add_floor, arrives, ground, move_to};
use super::super::super::{NavBounds, NavigationGraph};
use glam::Vec3;
use rusty_scene::Scene;

pub(super) fn doorway() -> Scene {
    let mut scene = Scene::new();
    scene.nav_settings.grid_spacing = 1.0;
    scene.nav_settings.bounds = Some(NavBounds::new(0.0, 20.0, 0.0, 10.0));
    scene.nav_settings.agent_radius = 0.4;
    add_floor(&mut scene, -1.0, 21.0, -1.0, 11.0);
    add_box(
        &mut scene,
        Vec3::new(9.8, 0.0, -1.0),
        Vec3::new(10.2, 3.0, 3.0),
    );
    add_box(
        &mut scene,
        Vec3::new(9.8, 0.0, 8.0),
        Vec3::new(10.2, 3.0, 11.0),
    );
    scene
}

pub(super) fn through(g: &NavigationGraph) -> bool {
    arrives(g, ground(g, 3, 5), ground(g, 17, 5))
}

/// An edit-mode sync, then the unchanged one that builds the polygons it deferred.
pub(super) fn settle(g: &mut NavigationGraph, scene: &Scene) -> crate::Rebake {
    let rebake = g.sync(scene);
    g.sync(scene);
    rebake
}

pub(super) fn baked(scene: &Scene) -> NavigationGraph {
    let mut g = NavigationGraph::from_scene(scene);
    g.bake(scene);
    g
}

#[test]
fn moving_a_static_box_closes_and_opens_a_corridor() {
    let mut scene = doorway();
    let door = add_box(
        &mut scene,
        Vec3::new(14.0, 0.0, 0.5),
        Vec3::new(15.0, 2.0, 3.5),
    );
    let mut g = baked(&scene);
    assert!(through(&g), "the doorway is open");
    move_to(&mut scene, door, Vec3::new(10.0, 1.0, 5.5));
    settle(&mut g, &scene);
    assert!(!through(&g), "the box blocks the doorway");
    move_to(&mut scene, door, Vec3::new(14.5, 1.0, 2.0));
    settle(&mut g, &scene);
    assert!(through(&g), "the doorway is open again");
}
