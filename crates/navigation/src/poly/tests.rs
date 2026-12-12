use glam::Vec3;

use crate::{NavPathStatus, NavSpan, NavigationGraph, ALL_AREAS};

/// 41 × 11 cells on 16-cell tiles: three tiles across.
fn strip() -> NavigationGraph {
    let mut g = NavigationGraph::new(0.0, 40.0, 0.0, 10.0, 1.0);
    g.tiles = crate::grid::TileGrid::new(g.tiles.origin, g.width, g.height, 16);
    let flat = NavSpan {
        y: 0.0,
        ceiling: f32::INFINITY,
        area: crate::WALKABLE_AREA,
        surface: crate::Surface::FLAT,
    };
    let all = crate::CellRect::all(&g);
    let mut cols = crate::bake::Columns::with_capacity(all.cells());
    (0..all.cells()).for_each(|_| cols.push_column([flat]));
    g.spans.clear();
    g.splice(all, &cols);
    g.rebuild_all_polygons();
    g
}

#[test]
fn a_path_crosses_tile_edges_in_one_straight_run() {
    let g = strip();
    assert_eq!(g.polygons.len(), 3, "a polygon mesh per tile");
    let (a, b) = (Vec3::new(2.0, 0.0, 5.0), Vec3::new(38.0, 0.0, 6.0));
    let tiles = |p: Vec3| g.poly_under(p).expect("on the mesh").tile;
    assert_ne!(tiles(a), tiles(b));
    let path = g.calculate_path(a, b);
    assert_eq!(path.status, NavPathStatus::Complete);
    assert_eq!(
        path.corners,
        vec![a, b],
        "the funnel pulls straight across the borders"
    );
    let corridor = g.path_between(a, b).expect("a corridor");
    let crossed: std::collections::BTreeSet<_> = corridor.iter().map(|r| r.tile).collect();
    assert_eq!(crossed.len(), 3, "through all three tiles: {corridor:?}");
}

#[test]
fn every_portal_has_its_way_back() {
    let g = strip();
    for r in g.poly_refs() {
        for p in g.portals(r) {
            assert!(
                g.portal_between(p.to, r).is_some(),
                "{r:?} -> {:?} is one way",
                p.to
            );
        }
    }
}

#[test]
fn a_border_with_no_tile_beyond_is_a_wall() {
    let g = strip();
    let hit = g
        .raycast_masked(
            Vec3::new(5.0, 0.0, 5.0),
            Vec3::new(-5.0, 0.0, 5.0),
            ALL_AREAS,
        )
        .expect("on the mesh");
    assert!(hit.hit);
    assert!(
        (hit.position.x + 0.5).abs() < 1e-4,
        "at the mesh's edge: {}",
        hit.position
    );
    let across = g
        .raycast_masked(
            Vec3::new(5.0, 0.0, 5.0),
            Vec3::new(35.0, 0.0, 2.0),
            ALL_AREAS,
        )
        .expect("on the mesh");
    assert!(!across.hit, "tile borders do not stop a walk");
}

#[test]
fn a_removed_tile_cuts_the_path_and_logs_only_its_ring() {
    let mut g = strip();
    let epoch = g.poly_log.epoch;
    let rect = g.tiles.span((1, 0));
    g.defer_polygons_over(&[rect]);
    let gone = g.poly_log.since(epoch).expect("logged");
    assert!(gone.contains(&(1, 0)));
    let path = g.calculate_path(Vec3::new(2.0, 0.0, 5.0), Vec3::new(38.0, 0.0, 5.0));
    assert_ne!(path.status, NavPathStatus::Complete);
    g.build_deferred_polygons();
    let path = g.calculate_path(Vec3::new(2.0, 0.0, 5.0), Vec3::new(38.0, 0.0, 5.0));
    assert_eq!(path.status, NavPathStatus::Complete);
}
