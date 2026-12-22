use std::collections::{BTreeMap, VecDeque};

use glam::Vec3;

use crate::test_support::{add_box, add_floor, add_obstacle, move_to};
use crate::{NavBounds, NavigationGraph, PolyRef};
use rusty_scene::Scene;

/// Tiles of 8 m, a wall along x = 20 with a gap at z = 20, and a deck with drops off it.
fn walled() -> Scene {
    let mut scene = Scene::new();
    let s = &mut scene.nav_settings;
    (s.grid_spacing, s.tile_size, s.agent_radius) = (0.5, 8.0, 0.5);
    s.drop_height = 2.0;
    s.bounds = Some(NavBounds::new(0.0, 63.0, 0.0, 63.0));
    add_floor(&mut scene, -1.0, 64.0, -1.0, 64.0);
    for (z0, z1) in [(-1.0, 18.0), (22.0, 64.0)] {
        add_box(
            &mut scene,
            Vec3::new(20.0, 0.0, z0),
            Vec3::new(21.0, 3.0, z1),
        );
    }
    add_box(
        &mut scene,
        Vec3::new(40.0, 0.0, 40.0),
        Vec3::new(50.0, 1.5, 50.0),
    );
    scene
}

/// The islands walked polygon by polygon, numbered by their lowest.
fn walked(g: &NavigationGraph) -> BTreeMap<PolyRef, u32> {
    let mut out = BTreeMap::new();
    let mut count = 0;
    for start in g.poly_refs() {
        if out.contains_key(&start) {
            continue;
        }
        out.insert(start, count);
        let mut queue = VecDeque::from([start]);
        while let Some(here) = queue.pop_front() {
            for p in g.portals(here) {
                if out.insert(p.to, count).is_none() {
                    queue.push_back(p.to);
                }
            }
        }
        count += 1;
    }
    out
}

fn assert_true(g: &NavigationGraph, what: &str) {
    let walked = walked(g);
    let map = g.island_map().expect("free");
    let held: BTreeMap<PolyRef, u32> = (g.poly_refs())
        .filter_map(|r| Some((r, map.of(r)?)))
        .collect();
    assert_eq!(held, walked, "{what}");
    assert_eq!(
        map.count(),
        walked.values().max().map_or(0, |m| m + 1) as usize
    );
    for (from, to) in g.link_steps() {
        let (a, b) = (walked[&from], walked[&to]);
        let leads = map.exits[a as usize].contains(&b);
        assert_eq!(leads, a != b, "{what}: a link's way out");
    }
}

#[test]
fn a_door_repairs_the_islands_from_its_tile_and_the_next() {
    let mut scene = walled();
    let mut g = NavigationGraph::from_scene(&scene);
    g.sync_changes(&mut scene);
    assert_true(&g, "baked");
    let count = |g: &NavigationGraph| g.island_map().expect("free").count();
    let (open, tiles) = (count(&g), g.tile_count());
    assert!(tiles >= 64 && g.link_steps().count() > 0);
    assert_eq!(g.islands.read.get(), tiles, "read whole, once");

    let door = Vec3::new(20.5, 1.0, 20.0);
    let id = add_obstacle(&mut scene, door, Vec3::new(1.0, 2.0, 6.0), true);
    g.sync_changes(&mut scene);
    assert_true(&g, "shut");
    assert_eq!(count(&g), open + 1, "the wall now parts the level");
    let read = g.islands.read.get() - tiles;
    assert!((1..=16).contains(&read), "{read} tiles read for a door");

    let far = Vec3::new(60.0, 1.0, 60.0);
    move_to(&mut scene, id, far);
    g.sync_changes(&mut scene);
    assert_true(&g, "open again, the obstacle elsewhere");
    assert_eq!(count(&g), open);
}

#[test]
fn the_islands_follow_whatever_changes_the_polygons() {
    let mut scene = walled();
    let mut g = NavigationGraph::from_scene(&scene);
    let bytes = g.bake_to_bytes(&scene);
    assert_true(&g, "baked");
    assert!(g.remove_tile((2, 2)), "a tile with polygons");
    assert_true(&g, "a tile unloaded");
    g.restore(&scene, &bytes).expect("current");
    assert_true(&g, "restored");
    for _ in 0..70 {
        g.touch_tile((1, 1));
    }
    assert_true(&g, "past what the log keeps");
    scene.nav_settings.bounds = Some(NavBounds::new(8.0, 90.0, 0.0, 63.0));
    g.sync(&scene);
    assert_true(&g, "regrown, before the new tiles are built");
    g.sync(&scene);
    assert_true(&g, "regrown");
    let tile = g.whole_tiles(Vec3::new(-1024.0, 0.0, 0.0)).expect("whole");
    g.translate(Vec3::new(-1024.0, 0.0, 0.0), tile);
    assert_true(&g, "a floating-origin shift");
    g.bake(&Scene::new());
    assert_true(&g, "an empty level");
    assert_eq!(g.island_map().expect("free").count(), 0);
}
