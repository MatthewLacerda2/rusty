use glam::Vec3;

use super::{baked, floored};
use crate::test_support::{add_box, move_to};
use crate::NavigationGraph;

fn same(a: &NavigationGraph, b: &NavigationGraph) {
    let all = |g: &NavigationGraph| format!("{:?}", g.polygon_tiles().collect::<Vec<_>>());
    assert_eq!(all(a), all(b));
}

#[test]
fn a_dragged_box_builds_the_polygons_a_full_bake_gives_once_it_stops() {
    let mut scene = floored(32.0, 24.0);
    let crate_id = add_box(
        &mut scene,
        Vec3::new(3.0, 0.0, 3.0),
        Vec3::new(5.0, 1.0, 5.0),
    );
    let mut g = baked(&scene);
    let first = format!("{:?}", g.polygon_tiles().collect::<Vec<_>>());
    for x in [12.0, 14.0, 16.0] {
        move_to(&mut scene, crate_id, Vec3::new(x, 0.5, 8.0));
        assert!(matches!(g.sync(&scene), crate::Rebake::Incremental(_)));
        let now = format!("{:?}", g.polygon_tiles().collect::<Vec<_>>());
        assert_eq!(now, first, "a drag defers: the polygons last built stay");
    }
    let revision = g.polygon_revision();
    assert_eq!(g.sync(&scene), crate::Rebake::Unchanged);
    assert_eq!(
        g.polygon_revision(),
        revision + 1,
        "built once, when it stopped"
    );
    same(&g, &baked(&scene));
    assert_eq!(g.sync(&scene), crate::Rebake::Unchanged);
    assert_eq!(g.polygon_revision(), revision + 1, "nothing left to build");
}

#[test]
fn a_removed_tile_drops_its_polygons() {
    let mut g = baked(&floored(24.0, 16.0));
    assert!(g.tile_polygons((1, 1)).is_some());
    g.remove_tile((1, 1));
    assert!(g.tile_polygons((1, 1)).is_none());
}

#[test]
fn a_whole_tile_origin_shift_moves_the_polygons_with_their_tiles() {
    let mut scene = floored(24.0, 16.0);
    add_box(
        &mut scene,
        Vec3::new(7.0, 0.0, 3.0),
        Vec3::new(9.0, 1.0, 5.0),
    );
    let mut g = NavigationGraph::new(0.0, 1.0, 0.0, 1.0, 0.5);
    g.start_tracked(&mut scene);
    g.sync_changes(&mut scene);
    let before = g.tile_polygons((0, 0)).expect("built").clone();
    let by = scene.shift_origin(glam::IVec3::new(1, 0, -1));
    g.shift_origin(&mut scene, by);
    let tiles = ((by.x / 8.0) as i32, (by.z / 8.0) as i32);
    assert_ne!(tiles, (0, 0));
    let after = g.tile_polygons(tiles).expect("moved with its key");
    assert_eq!(after.polys, before.polys);
    let w = |m: &crate::TilePolyMesh| m.world(m.verts[0]);
    assert_eq!(w(after), w(&before) + by);
}

#[test]
fn a_bounds_change_rebuilds_the_polygons_a_full_bake_gives() {
    let mut scene = floored(24.0, 16.0);
    add_box(
        &mut scene,
        Vec3::new(7.0, 0.0, 3.0),
        Vec3::new(9.5, 1.0, 5.0),
    );
    let mut g = baked(&scene);
    for b in [(0.0, 30.0, 0.0, 20.0), (4.0, 20.0, 2.0, 14.0)] {
        scene.nav_settings.bounds = Some(crate::NavBounds::new(b.0, b.1, b.2, b.3));
        g.sync(&scene);
        g.sync(&scene);
        same(&g, &baked(&scene));
    }
}

#[test]
fn play_rebake_rebuilds_the_touched_polygons_at_once() {
    let mut scene = floored(32.0, 24.0);
    let crate_id = add_box(
        &mut scene,
        Vec3::new(3.0, 0.0, 3.0),
        Vec3::new(5.0, 1.0, 5.0),
    );
    let mut g = NavigationGraph::new(0.0, 1.0, 0.0, 1.0, 0.5);
    g.start_tracked(&mut scene);
    let tiles = g.polygon_tiles().count();
    move_to(&mut scene, crate_id, Vec3::new(16.0, 0.5, 8.0));
    assert!(matches!(
        g.sync_changes(&mut scene),
        crate::Rebake::Incremental(_)
    ));
    assert_eq!(
        g.polygon_tiles().count(),
        tiles,
        "every tile has its polygons"
    );
    same(&g, &baked(&scene));
}

#[test]
fn a_deferred_change_survives_the_bounds_growing_on_the_low_side() {
    let mut scene = floored(32.0, 24.0);
    let crate_id = add_box(
        &mut scene,
        Vec3::new(11.0, 0.0, 11.0),
        Vec3::new(13.0, 1.0, 13.0),
    );
    let mut g = baked(&scene);
    move_to(&mut scene, crate_id, Vec3::new(28.0, 0.5, 20.0));
    assert!(matches!(g.sync(&scene), crate::Rebake::Incremental(_)));
    scene.nav_settings.bounds = Some(crate::NavBounds::new(-16.0, 32.0, 0.0, 24.0));
    assert!(matches!(g.sync(&scene), crate::Rebake::Incremental(_)));
    assert_eq!(g.sync(&scene), crate::Rebake::Unchanged);
    same(&g, &baked(&scene));
}
