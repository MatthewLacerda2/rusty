//! A search held across ticks carries over a tile rebuild that misses what it reached.

use glam::Vec3;

use super::super::super::test_support::{add_floor, add_obstacle, move_to};
use super::super::super::{tick_obstacles, NavBounds, NavigationGraph};
use super::{agent, spawn, DT};
use rusty_scene::Scene;

/// 8 m tiles along a 64 m strip; a carving door in the far corner's tile.
fn strip() -> (Scene, u32) {
    let mut scene = Scene::new();
    scene.nav_settings.grid_spacing = 0.5;
    scene.nav_settings.tile_size = 8.0;
    scene.nav_settings.bounds = Some(NavBounds::new(0.0, 64.0, 0.0, 16.0));
    add_floor(&mut scene, -1.0, 65.0, -1.0, 17.0);
    let door = add_obstacle(&mut scene, Vec3::new(60.0, 0.5, 12.0), Vec3::ONE, true);
    (scene, door)
}

/// Ticks until a path from the west end to the middle is planned, one polygon a tick, the door
/// toggling every `toggle` ticks (0: never).
fn ticks_to_plan(toggle: usize) -> usize {
    let (mut scene, door) = strip();
    let mut g = NavigationGraph::from_scene(&scene);
    g.start_tracked(&mut scene);
    g.set_pathfinding_iterations_per_frame(1);
    let id = spawn(
        &mut scene,
        Vec3::new(2.0, 0.0, 2.0),
        Vec3::new(40.0, 0.0, 2.0),
    );
    for tick in 1..2_000 {
        if toggle > 0 && tick % toggle == 0 {
            let z = if (tick / toggle) % 2 == 1 { 14.0 } else { 12.0 };
            move_to(&mut scene, door, Vec3::new(60.0, 0.5, z));
        }
        tick_obstacles(&mut scene, DT);
        g.sync_changes(&mut scene);
        g.tick_nav_agents(&mut scene, DT);
        if agent(&scene, id).path_planned {
            return tick;
        }
    }
    panic!("starved: no path after 2000 ticks");
}

#[test]
fn a_door_toggling_every_3_ticks_far_away_never_restarts_a_held_search() {
    let quiet = ticks_to_plan(0);
    assert!(quiet > 3, "the search spans ticks: {quiet}");
    assert_eq!(
        ticks_to_plan(3),
        quiet,
        "the door's rebuilds miss the search"
    );
}
