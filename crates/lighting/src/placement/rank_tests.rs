use glam::Vec3;

use super::super::spaces::Spaces;
use super::super::test_level::{block, boxes};
use super::super::{plan_light_probes, plan_reflection_probes, survey, triangles};
use super::super::{Floors, Layout, ReflectionPlacement, ReflectionPlan};
use super::*;
use crate::lightmap::Rays;
use rusty_scene::Scene;

fn add(scene: &mut Scene, (x0, z0): (f32, f32), (x1, z1): (f32, f32), (y0, y1): (f32, f32)) {
    block(scene, Vec3::new(x0, y0, z0), Vec3::new(x1, y1, z1));
}

/// Three 8 m rooms in a row, a door between each two, and a sealed hall beside them. A
/// `screen` in the middle room hides the last one's door from the first.
fn rooms(screen: bool) -> Scene {
    let mut scene = Scene::new();
    let s = &mut scene;
    add(s, (-0.3, -0.3), (38.3, 8.3), (-0.3, 0.0));
    add(s, (-0.3, -0.3), (38.3, 8.3), (4.0, 4.3));
    add(s, (-0.3, -0.3), (38.3, 0.0), (0.0, 4.0));
    add(s, (-0.3, 8.0), (38.3, 8.3), (0.0, 4.0));
    for x in [-0.3, 24.0, 38.0] {
        add(s, (x, 0.0), (x + 0.3, 8.0), (0.0, 4.0));
    }
    for x in [7.85, 15.85] {
        add(s, (x, 0.0), (x + 0.3, 3.0), (0.0, 4.0));
        add(s, (x, 5.0), (x + 0.3, 8.0), (0.0, 4.0));
    }
    if screen {
        add(s, (11.7, 1.8), (12.3, 6.2), (0.0, 4.0));
    }
    scene
}

const FIRST: Vec3 = Vec3::new(4.0, 1.5, 4.0);
const MIDDLE: Vec3 = Vec3::new(9.5, 1.5, 4.0);
const LAST: Vec3 = Vec3::new(20.0, 1.5, 4.0);
const SEALED: Vec3 = Vec3::new(31.0, 1.5, 4.0);

fn layout(scene: &Scene) -> Layout {
    let solids = boxes(scene);
    Layout {
        spaces: Spaces::find(&solids, 0.5),
        rays: Rays::build(triangles(&solids)),
        actors: Vec::new(),
    }
}

/// As a navmesh whose actors reach the first room alone would tell it.
fn first_room(scene: &Scene) -> Floors {
    let mut floors = survey(scene, None, 0.5).expect("a floor");
    let grid = &mut floors.grid;
    for i in 0..grid.cells.len() {
        if grid.centre(i % grid.width, i / grid.width).x > 7.8 {
            grid.cells[i] = None;
        }
    }
    grid.upper.clear();
    floors.walked = true;
    floors
}

fn ranks(screen: bool, walked: bool) -> [Rank; 4] {
    let scene = rooms(screen);
    let layout = layout(&scene);
    let mut floors = first_room(&scene);
    floors.walked = walked;
    let spaces = layout.spaces.as_ref().expect("rooms");
    let ranks = of(spaces, &layout.rays, Some(&floors));
    [FIRST, MIDDLE, LAST, SEALED].map(|at| ranks[spaces.at(at).expect("a room")])
}

#[test]
fn a_space_is_reached_seen_through_the_doors_or_neither() {
    use Rank::{Other, Reached, Seen};
    assert_eq!(ranks(false, true), [Reached, Seen, Seen, Other]);
    assert_eq!(ranks(true, true), [Reached, Seen, Other, Other]);
    assert_eq!(ranks(true, false), [Reached; 4], "no navmesh");
}

fn planned(floors: &Floors, max_probes: usize) -> Vec<ReflectionPlan> {
    let scene = rooms(false);
    let params = ReflectionPlacement {
        max_probes,
        ..ReflectionPlacement::default()
    };
    plan_reflection_probes(&scene, &layout(&scene), Some(floors), &params, &[])
}

#[test]
fn past_the_ceiling_every_space_left_out_ranks_under_every_one_kept() {
    let scene = rooms(false);
    let layout = layout(&scene);
    let spaces = layout.spaces.as_ref().expect("rooms");
    let mut floors = first_room(&scene);
    let ranks = of(spaces, &layout.rays, Some(&floors));
    let all = planned(&floors, 64);
    let rank = |p: &ReflectionPlan| match spaces.at(p.position) {
        Some(s) => ranks[s],
        None => Rank::Other,
    };
    let few = planned(&floors, all.len() / 2);
    assert_eq!(few.len(), all.len() / 2);
    let left = all.iter().filter(|p| !few.contains(p));
    let best_left = left.map(&rank).max();
    assert!(few.iter().map(&rank).min() >= best_left, "{few:?}");
    let holds = |plans: &[ReflectionPlan], at: Vec3| plans.iter().any(|p| p.probe().contains(at));
    assert!(holds(&few, FIRST) && !holds(&few, SEALED), "{few:?}");
    floors.walked = false;
    let by_size = planned(&floors, all.len() / 2);
    assert!(holds(&by_size, SEALED), "the largest: {by_size:?}");
}

#[test]
fn only_a_navmesh_makes_the_light_probes_coarser_where_no_one_goes() {
    let scene = rooms(false);
    let layout = layout(&scene);
    let mut floors = first_room(&scene);
    let sealed = |floors: &Floors| {
        let probes = plan_light_probes(&scene, &layout, Some(floors), 4.0, &[]);
        let spaces = layout.spaces.as_ref().expect("rooms");
        let room = spaces.at(SEALED);
        probes.iter().filter(|&&p| spaces.at(p) == room).count()
    };
    // Sealed air gets no probe on a navmesh, so the far room, which is only seen, tells.
    let far = |floors: &Floors| {
        let probes = plan_light_probes(&scene, &layout, Some(floors), 4.0, &[]);
        let inside = |p: &&Vec3| p.x > 16.2 && p.x < 23.8 && p.y < 4.0 && p.y > 0.0;
        probes.iter().filter(inside).count()
    };
    let ranked = far(&floors);
    assert_eq!(sealed(&floors), 0);
    floors.walked = false;
    let even = far(&floors);
    assert!(ranked < even, "{ranked} against {even}");
}
