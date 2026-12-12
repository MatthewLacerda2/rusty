use glam::Vec3;

use super::super::super::test_support::{add_box, add_floor};
use super::super::super::{NavBounds, NavigationGraph, ALL_AREAS};
use super::{agent, level, spawn, sync_path, DT};
use rusty_components::NavPathStatus;
use rusty_scene::Scene;

#[test]
fn a_mask_changed_mid_search_plans_with_the_new_mask() {
    let mut g = level();
    let (from, to) = (Vec3::new(15.0, 0.0, 2.0), Vec3::new(15.0, 0.0, 28.0));
    let all = sync_path(&g, from, to);
    let left = all.iter().map(|p| p.x).sum::<f32>() < 15.0 * all.len() as f32;
    g.by_hand(&super::level_scene(30.0));
    g.edit_spans(|s| {
        for r in s.span_refs().collect::<Vec<_>>() {
            if (s.span_world(r).x < 10.0) == left && s.span_world(r).z > 4.0 {
                s.spans[r.index as usize].area = 5;
            }
        }
    });
    let mask = ALL_AREAS & !(1 << 5);
    let mut scene = Scene::new();
    let id = spawn(&mut scene, from, to);
    g.set_pathfinding_iterations_per_frame(1);
    g.tick_nav_agents(&mut scene, DT);
    assert!(g.requests.borrow().active.is_some(), "mid-flight");
    scene
        .world
        .nav_agent_mut(id)
        .expect("agent")
        .set_area_mask(mask);
    for _ in 0..2000 {
        g.tick_nav_agents(&mut scene, DT);
        if agent(&scene, id).path_planned {
            break;
        }
    }
    let a = agent(&scene, id);
    let goal = g.sample_position(to, 8.0).expect("goal");
    let masked = g.calculate_path_masked(from, goal, mask);
    let want: Vec<Vec3> = masked.corners.into_iter().skip(1).collect();
    assert!(
        a.path_planned && a.cached_path == want,
        "{:?}",
        a.cached_path
    );
    assert_ne!(a.cached_path, all, "the forbidden side is avoided");
}

fn crate_scene() -> NavigationGraph {
    let mut scene = Scene::new();
    add_floor(&mut scene, -1.0, 41.0, -1.0, 41.0);
    add_box(
        &mut scene,
        Vec3::new(30.0, 0.0, 30.0),
        Vec3::new(36.0, 2.0, 36.0),
    );
    add_box(
        &mut scene,
        Vec3::new(-1.0, 0.0, 20.0),
        Vec3::new(35.0, 2.0, 21.0),
    );
    scene.nav_settings.bounds = Some(NavBounds::new(0.0, 40.0, 0.0, 40.0));
    NavigationGraph::from_scene(&scene)
}

/// The island is searched out well under the cap, so the first partial path already ends at the
/// crate's foot and is not asked again.
#[test]
fn a_partial_path_to_a_crate_top_ends_at_its_foot() {
    let g = crate_scene();
    let mut scene = Scene::new();
    let top = Vec3::new(33.0, 2.0, 33.0);
    let id = spawn(&mut scene, Vec3::new(2.0, 0.0, 2.0), top);
    while !agent(&scene, id).path_planned {
        g.tick_nav_agents(&mut scene, DT);
    }
    let a = agent(&scene, id);
    let end = *a.cached_path.last().expect("a partial path");
    assert_eq!(a.path_status, NavPathStatus::Partial);
    assert!(a.replan_from.is_none(), "searched out, not capped");
    assert!(
        end.x > 28.0 && end.z > 28.0 && end.y < 0.5,
        "at the crate's foot: {end}"
    );
    for _ in 0..1800 {
        g.tick_nav_agents(&mut scene, DT);
    }
    let at = scene.world.world_position(id);
    assert!(at.x > 28.0 && at.z > 28.0, "walked there: {at}");
    let asked = g.requests.borrow().issued();
    for _ in 0..120 {
        g.tick_nav_agents(&mut scene, DT);
    }
    assert!(
        g.requests.borrow().issued() - asked <= 1,
        "no ask every tick"
    );
}
