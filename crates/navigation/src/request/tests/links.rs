use glam::Vec3;

use super::super::super::test_support::{add_box, add_floor};
use super::super::super::{NavBounds, NavigationGraph};
use super::{agent, spawn, DT};
use rusty_scene::Scene;

fn ledge() -> NavigationGraph {
    let mut scene = Scene::new();
    scene.nav_settings.grid_spacing = 1.0;
    scene.nav_settings.bounds = Some(NavBounds::new(0.0, 60.0, 0.0, 10.0));
    scene.nav_settings.drop_height = 4.0;
    add_floor(&mut scene, -1.0, 61.0, -1.0, 11.0);
    add_box(
        &mut scene,
        Vec3::new(-1.0, 0.0, -1.0),
        Vec3::new(8.0, 3.0, 11.0),
    );
    NavigationGraph::from_scene(&scene)
}

/// Ten times the usual speed: it walks well while a sliced search runs.
fn fast(scene: &mut Scene, id: u32) {
    let mut a = scene.world.nav_agent_mut(id).expect("agent");
    (a.speed, a.acceleration) = (40.0, 400.0);
}

/// Thin pillars every 2 m: many polygons, so a search spans many ticks of a small budget.
pub(super) fn pillars(scene: &mut Scene, (x0, x1): (f32, f32), (z0, z1): (f32, f32)) {
    let mut x = x0;
    while x <= x1 {
        let mut z = z0;
        while z <= z1 {
            add_box(
                scene,
                Vec3::new(x, 0.0, z),
                Vec3::new(x + 0.3, 2.0, z + 0.3),
            );
            z += 2.0;
        }
        x += 2.0;
    }
}

#[test]
fn no_path_is_installed_while_the_agent_crosses_a_link() {
    let g = ledge();
    let mut scene = Scene::new();
    // Queued ahead of it, these keep its request waiting a tick each.
    let busy: Vec<u32> = (0..30)
        .map(|i| {
            let z = 1.0 + (i % 8) as f32;
            spawn(&mut scene, Vec3::new(20.0, 0.0, z), Vec3::new(50.0, 0.0, z))
        })
        .collect();
    let id = spawn(
        &mut scene,
        Vec3::new(2.0, 3.0, 5.0),
        Vec3::new(55.0, 0.0, 5.0),
    );
    fast(&mut scene, id);
    g.tick_nav_agents(&mut scene, DT);
    for &b in &busy {
        // Up the ledge, which no drop leads back to: each search spends its whole island.
        scene.world.nav_agent_mut(b).expect("agent").target = Vec3::new(2.0, 3.0, 5.0);
    }
    assert!(
        !agent(&scene, id).path_links.is_empty(),
        "the path drops off the ledge"
    );
    g.set_pathfinding_iterations_per_frame(1);
    scene.world.nav_agent_mut(id).expect("agent").target = Vec3::new(55.0, 0.0, 6.0);
    let mut ticks = 0;
    while agent(&scene, id).off_mesh_link.is_none() {
        assert!(ticks < 600, "reaches the ledge");
        g.tick_nav_agents(&mut scene, DT);
        ticks += 1;
    }
    assert!(
        agent(&scene, id).path_request != 0,
        "the request was still waiting"
    );
    let crossing = agent(&scene, id).cached_path;
    while agent(&scene, id).off_mesh_link.is_some() {
        g.tick_nav_agents(&mut scene, DT);
        let a = agent(&scene, id);
        assert_eq!(a.cached_path, crossing, "no path lands mid-drop");
    }
    g.set_pathfinding_iterations_per_frame(4096);
    for _ in 0..1200 {
        g.tick_nav_agents(&mut scene, DT);
    }
    let at = scene.world.world_position(id);
    assert!(
        at.distance(Vec3::new(55.0, 0.0, 6.0)) < 1.0,
        "re-asked on landing: {at}"
    );
}

#[test]
fn a_delivered_path_skips_the_corner_walked_past() {
    let mut level = super::level_scene(30.0);
    pillars(&mut level, (1.0, 8.0), (8.0, 29.0));
    let g = NavigationGraph::from_scene(&level);
    let mut scene = Scene::new();
    let id = spawn(
        &mut scene,
        Vec3::new(12.0, 0.0, 3.0),
        Vec3::new(2.0, 0.0, 3.0),
    );
    fast(&mut scene, id);
    g.tick_nav_agents(&mut scene, DT);
    g.set_pathfinding_iterations_per_frame(1);
    let goal = Vec3::new(5.0, 0.0, 28.0);
    scene.world.nav_agent_mut(id).expect("agent").target = goal;
    g.tick_nav_agents(&mut scene, DT);
    while agent(&scene, id).path_request != 0 {
        g.tick_nav_agents(&mut scene, DT);
    }
    let a = agent(&scene, id);
    let at = scene.world.world_position(id);
    assert!(a.cached_path[0].x >= 9.0, "the path turns at the corner");
    assert!(at.x < 8.0, "which it walked past while it waited: {at}");
    assert!(a.path_cursor >= 1, "which the agent does not walk back to");
    assert!(a.cached_path[a.path_cursor].z > 4.0, "it heads north");
}
