//! A streamed piece's navmesh: a tile a tick, nearest the source first, and in the end the
//! navmesh a full bake of the World gives; any other change still lands on its own tick.

use glam::{IVec3, Vec3};
use rusty::edit::split::split_scene;
use rusty::navigation::test_support::add_box;
use rusty::navigation::{NavPathStatus, NavigationGraph, TileKey, TilePolyMesh};
use rusty::scene::create::create_entity;
use rusty::scene::Scene;

use super::City;

/// A navmesh tile's side, and a piece's.
const TILE: f32 = 32.0;
const PIECE: f32 = 2.0 * TILE;
const NEAR: f32 = 10.0;

/// Four pieces along X, each a floor of 2 x 2 tiles with a wall in each.
fn street(tag: &str) -> City {
    let dir = crate::temp::dir().join(tag);
    std::fs::create_dir_all(&dir).unwrap();
    let mut scene = Scene::new();
    create_entity(&mut scene, "Walker", None);
    for piece in 0..4 {
        let x = piece as f32 * PIECE;
        let floor = Vec3::new(PIECE - 1.0, 0.1, PIECE - 1.0);
        let corner = Vec3::new(x + 0.5, 0.0, 0.5);
        add_box(&mut scene, corner, corner + floor);
        for (dx, dz) in [(8.0, 8.0), (40.0, 8.0), (8.0, 40.0), (40.0, 40.0)] {
            let at = Vec3::new(x + dx, 0.0, dz);
            let wall = add_box(&mut scene, at, at + Vec3::new(9.0, 3.0, 2.0));
            scene.world.set_name(wall, format!("Wall{piece}_{dx}_{dz}"));
        }
    }
    let path = dir.join("city.scene").to_string_lossy().into_owned();
    rusty::edit::save_to_file(&scene, &path).unwrap();
    split_scene(&path, Vec3::splat(PIECE)).unwrap();
    let mut city = City::closed(&dir, tag);
    city.start();
    city.lua(&format!("Streaming.SetRange({NEAR}, {})", 2.0 * NEAR));
    city
}

fn stand(city: &City, x: f32) {
    city.walk_to(Vec3::new(x, 0.0, 0.5 * TILE));
}

fn tiles(nav: &NavigationGraph) -> Vec<(TileKey, TilePolyMesh)> {
    nav.polygon_tiles().map(|(k, m)| (k, m.clone())).collect()
}

fn with_nav<T>(city: &City, run: impl FnOnce(&NavigationGraph) -> T) -> T {
    run(&city.harness.world.borrow().nav().borrow())
}

fn matches_a_full_bake(city: &City) -> bool {
    let baked = city.with(|scene| {
        let mut nav = NavigationGraph::new(0.0, 1.0, 0.0, 1.0, scene.nav_settings.grid_spacing);
        nav.bake(scene);
        tiles(&nav)
    });
    with_nav(city, tiles) == baked
}

/// The tiles in the order they were rebuilt, one a tick.
fn settle(city: &City) -> Vec<TileKey> {
    let mut order = Vec::new();
    for _ in 0..60 {
        let before = with_nav(city, tiles);
        let revision = with_nav(city, NavigationGraph::polygon_revision);
        city.step(1);
        let builds = with_nav(city, NavigationGraph::polygon_revision) - revision;
        assert!(builds <= 1, "one build a tick, not {builds}");
        if builds == 1 {
            assert_eq!(with_nav(city, NavigationGraph::last_rebuilt).tiles, 1);
        }
        let now = with_nav(city, tiles);
        order.extend(now.iter().filter(|t| !before.contains(t)).map(|t| t.0));
    }
    order
}

#[test]
fn a_piece_that_joins_or_leaves_rebuilds_a_tile_a_tick_and_ends_as_a_full_bake() {
    let city = street("stream_nav_walk");
    stand(&city, 10.0);
    let order = settle(&city);
    assert_eq!(order.first(), Some(&(0, 0)), "the source's tile: {order:?}");
    assert!(matches_a_full_bake(&city), "the first piece");
    stand(&city, PIECE - 5.0);
    settle(&city);
    assert_eq!(city.loaded().len(), 2);
    assert!(matches_a_full_bake(&city), "the second beside it");
    let over = with_nav(&city, |nav| {
        nav.calculate_path(Vec3::new(4.0, 0.0, 4.0), Vec3::new(100.0, 0.0, 4.0))
    });
    assert_eq!(over.status, NavPathStatus::Partial, "a metre's gap");

    stand(&city, 1.5 * PIECE);
    settle(&city);
    assert_eq!(city.loaded().len(), 1, "the first left");
    assert!(matches_a_full_bake(&city), "and took its navmesh");
}

#[test]
fn a_change_a_script_makes_in_a_piece_lands_on_its_own_tick() {
    let city = street("stream_nav_script");
    stand(&city, 10.0);
    settle(&city);
    city.lua("Scene.DestroyEntity(Scene.FindEntityByName('Wall0_40_40'))");
    city.lua("Scene.DestroyEntity(Scene.FindEntityByName('Wall0_8_8'))");
    city.step(2);
    assert!(matches_a_full_bake(&city), "both tiles at once");
}

#[test]
fn a_change_in_a_tile_being_built_takes_it_over() {
    let city = street("stream_nav_over");
    stand(&city, 10.0);
    while city.loaded().is_empty() {
        city.step(1);
    }
    // The next tick reads the piece, the one after starts the source's tile and, at its tail,
    // takes the wall out of it.
    city.step(1);
    city.lua("Scene.DestroyEntity(Scene.FindEntityByName('Wall0_8_8'))");
    city.step(2);
    assert!(with_nav(&city, tiles).len() < 4, "the rest still wait");
    settle(&city);
    assert!(matches_a_full_bake(&city));
}

#[test]
fn an_origin_shift_keeps_the_tiles_that_wait() {
    let city = street("stream_nav_shift");
    stand(&city, 10.0);
    while with_nav(&city, NavigationGraph::polygon_count) == 0 {
        city.step(1);
    }
    assert!(with_nav(&city, tiles).len() < 4, "the rest still wait");
    {
        let world = city.harness.world.borrow();
        let (mut scene, mut nav) = (world.scene().borrow_mut(), world.nav().borrow_mut());
        nav.sync_changes(&mut scene);
        let by = scene.shift_origin(IVec3::new(1, 0, 0));
        nav.shift_origin(&mut scene, by);
    }
    settle(&city);
    assert!(matches_a_full_bake(&city));
}
