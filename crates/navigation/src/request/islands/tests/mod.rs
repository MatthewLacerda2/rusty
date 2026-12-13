use glam::Vec3;

use super::super::super::astar::MAX_SEARCH_NODES;
use super::super::super::test_support::{add_box, add_floor};
use super::super::super::{NavBounds, NavPathStatus, NavigationGraph, ALL_AREAS};
use super::UNREACHABLE_SEARCH_NODES;
use rusty_scene::Scene;

fn level() -> NavigationGraph {
    NavigationGraph::from_scene(&level_scene())
}

fn level_scene() -> Scene {
    let mut scene = Scene::new();
    add_floor(&mut scene, -1.0, 41.0, -1.0, 41.0);
    add_box(
        &mut scene,
        Vec3::new(30.0, 0.0, 30.0),
        Vec3::new(36.0, 2.0, 36.0),
    );
    scene.nav_settings.bounds = Some(NavBounds::new(0.0, 40.0, 0.0, 40.0));
    scene
}

#[test]
fn a_goal_on_an_island_is_searched_briefly() {
    let g = level();
    let start = g.snap(Vec3::new(2.0, 0.0, 2.0)).expect("floor");
    let top = g.snap(Vec3::new(33.0, 2.0, 33.0)).expect("crate top");
    let floor = g.snap(Vec3::new(38.0, 0.0, 38.0)).expect("floor");
    assert_eq!(g.search_cap(start, top), UNREACHABLE_SEARCH_NODES);
    assert_eq!(g.search_cap(start, floor), MAX_SEARCH_NODES);
    let path = g.calculate_path(Vec3::new(2.0, 0.0, 2.0), Vec3::new(33.0, 2.0, 33.0));
    assert_eq!(path.status, NavPathStatus::Partial);
    let end = *path.corners.last().expect("a path");
    assert!(
        end.y < 0.5 && end.x > 20.0,
        "but headed for the crate: {end}"
    );
}

#[test]
fn a_goal_in_a_masked_out_area_ends_partial_beside_it() {
    let mut g = NavigationGraph::new(0.0, 30.0, 0.0, 30.0, 1.0);
    g.edit_spans(|s| {
        for (gx, gz) in (25..=30).flat_map(|x| (25..=30).map(move |z| (x, z))) {
            let mut span = s.spans_at(gx, gz)[0];
            span.area = 5;
            s.set_column(gx, gz, &[span]);
        }
    });
    let goal = Vec3::new(28.0, 0.0, 28.0);
    let path = g.calculate_path_masked(Vec3::ZERO, goal, ALL_AREAS & !(1 << 5));
    assert_eq!(path.status, NavPathStatus::Partial);
    let end = *path.corners.last().expect("a partial path");
    assert!(
        end.distance(goal) < 4.5,
        "at the masked square's edge: {end}"
    );
}

#[test]
fn the_map_is_built_once_per_change_of_the_polygons() {
    let mut g = level();
    let (a, b) = (Vec3::new(2.0, 0.0, 2.0), Vec3::new(38.0, 0.0, 38.0));
    g.calculate_path(a, b);
    g.calculate_path(b, a);
    assert_eq!(g.islands.builds.get(), 1, "built once for both");
    g.by_hand(&level_scene());
    g.set_column(20, 20, &[]);
    g.calculate_path(a, b);
    assert_eq!(g.islands.builds.get(), 2, "the polygons changed");
}
