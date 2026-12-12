use glam::{IVec3, Vec3};

use crate::NavigationGraph;
use rusty_scene::Scene;

fn floor_scene() -> Scene {
    let mut s = Scene::new();
    let id = rusty_scene::create::create_entity(
        &mut s,
        "Floor",
        Some(rusty_scene::create::Primitive::Plane),
    );
    if let Some(mut t) = s.world.transform_mut(id) {
        t.position = Vec3::new(30_000.0, 0.0, 0.0);
        t.scale = Vec3::splat(4.0);
    }
    s.world.set_static(id, true);
    s
}

#[test]
fn a_shift_moves_the_navmesh_with_the_floor_and_rebakes_nothing() {
    let mut scene = floor_scene();
    let mut nav = NavigationGraph::new(0.0, 1.0, 0.0, 1.0, 0.25);
    nav.start_tracked(&mut scene);
    let generation = nav.bake_generation;
    let on = nav.world_to_grid(Vec3::new(30_000.0, 0.0, 0.0));
    nav.sync_changes(&mut scene);
    let by = scene.shift_origin(IVec3::new(29, 0, 0));
    nav.shift_origin(&mut scene, by);
    assert_eq!(nav.world_to_grid(Vec3::new(30_000.0, 0.0, 0.0) + by), on);
    assert_eq!(nav.sync_changes(&mut scene), crate::Rebake::Unchanged);
    assert_eq!(nav.bake_generation, generation, "no bake after the shift");
}

#[test]
fn a_path_asked_after_the_shift_is_the_one_before_moved_by_it() {
    let mut scene = floor_scene();
    let mut nav = NavigationGraph::new(0.0, 1.0, 0.0, 1.0, 0.25);
    nav.start_tracked(&mut scene);
    let (a, b) = (
        Vec3::new(29_997.0, 0.0, -2.0),
        Vec3::new(30_003.0, 0.0, 2.0),
    );
    let before = nav.calculate_path(a, b).corners;
    nav.sync_changes(&mut scene);
    let by = scene.shift_origin(IVec3::new(29, 0, 0));
    nav.shift_origin(&mut scene, by);
    let after = nav.calculate_path(a + by, b + by).corners;
    assert!(
        !before.is_empty() && before.len() == after.len(),
        "{before:?} {after:?}"
    );
    for (p, q) in before.iter().zip(&after) {
        assert!((*p + by - *q).length() < 0.01, "{p} moved to {q}");
    }
}

#[test]
fn a_tile_the_step_does_not_divide_rebakes_and_keeps_the_path() {
    let mut scene = floor_scene();
    scene.nav_settings.tile_size = 30.0;
    let mut nav = NavigationGraph::new(0.0, 1.0, 0.0, 1.0, 0.25);
    nav.start_tracked(&mut scene);
    assert!(
        nav.whole_tiles(Vec3::X * 1024.0).is_none(),
        "120 cells a tile"
    );
    let (a, b) = (
        Vec3::new(29_997.0, 0.0, -2.0),
        Vec3::new(30_003.0, 0.0, 2.0),
    );
    let before = nav.calculate_path(a, b).corners;
    nav.sync_changes(&mut scene);
    let generation = nav.bake_generation;
    let by = scene.shift_origin(IVec3::new(29, 0, 0));
    nav.shift_origin(&mut scene, by);
    assert_ne!(nav.bake_generation, generation, "rebaked");
    let after = nav.calculate_path(a + by, b + by).corners;
    let (first, last) = (after.first().copied(), after.last().copied());
    assert_eq!((first, last), (Some(a + by), Some(b + by)), "{after:?}");
    let (lb, la) = (crate::path_length(&before), crate::path_length(&after));
    assert!(
        (lb - la).abs() < 0.01 * lb,
        "the rebuilt polygons keep its length: {before:?} {after:?}"
    );
}

/// Authored bounds framing the far floor, in authored space.
fn bounded_scene(tile_size: Option<f32>) -> Scene {
    let mut scene = floor_scene();
    scene.nav_settings.bounds = Some(crate::NavBounds::new(29_980.0, 30_020.0, -20.0, 20.0));
    if let Some(t) = tile_size {
        scene.nav_settings.tile_size = t;
    }
    scene
}

#[test]
fn authored_bounds_move_with_the_world_through_a_later_rebake() {
    for tile_size in [None, Some(30.0)] {
        let mut scene = bounded_scene(tile_size);
        let mut nav = NavigationGraph::new(0.0, 1.0, 0.0, 1.0, 0.25);
        nav.start_tracked(&mut scene);
        nav.sync_changes(&mut scene);
        let by = scene.shift_origin(IVec3::new(29, 0, 0));
        nav.shift_origin(&mut scene, by);
        // A static placed after the shift: the sync that follows reframes on the bounds.
        let near = Vec3::new(30_010.0, 0.0, 10.0) + by;
        crate::test_support::add_box(&mut scene, near, near + Vec3::new(1.0, 2.0, 1.0));
        nav.sync_changes(&mut scene);
        let b = nav.bounds();
        assert!(
            b.min_x <= 29_980.0 + by.x && b.max_x >= 30_020.0 + by.x,
            "{tile_size:?}: the grid frames the shifted floor, {b:?}"
        );
        let (a, z) = (
            Vec3::new(29_997.0, 0.0, -2.0) + by,
            Vec3::new(30_003.0, 0.0, 2.0) + by,
        );
        let path = nav.calculate_path(a, z).corners;
        assert!(
            !path.is_empty(),
            "{tile_size:?}: the agents keep the navmesh"
        );
    }
}

#[test]
fn a_whole_tile_shift_lands_the_links_on_the_moved_polygons() {
    use crate::test_support::{add_box, add_floor};
    let mut scene = Scene::new();
    scene.nav_settings.grid_spacing = 1.0;
    scene.nav_settings.drop_height = 4.0;
    add_floor(&mut scene, -1.0, 21.0, -1.0, 11.0);
    add_box(
        &mut scene,
        Vec3::new(-1.0, 0.0, -1.0),
        Vec3::new(8.0, 3.0, 11.0),
    );
    let mut nav = NavigationGraph::from_scene(&scene);
    let (a, b) = (Vec3::new(2.0, 3.0, 5.0), Vec3::new(18.0, 0.0, 5.0));
    let before = nav.calculate_path(a, b);
    assert!(!before.links.is_empty(), "the path drops off the ledge");
    let by = Vec3::new(nav.grid_spacing * nav.tile_side() as f32, 0.0, 0.0);
    let tiles = nav.whole_tiles(by).expect("a whole tile");
    nav.translate(by, tiles);
    let after = nav.calculate_path(a + by, b + by);
    assert_eq!(after.links.len(), before.links.len(), "{after:?}");
    assert_eq!(after.corners.len(), before.corners.len());
}
