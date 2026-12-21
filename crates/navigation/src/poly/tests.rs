use glam::Vec3;

use crate::{NavPathStatus, NavigationGraph, ALL_AREAS};

/// 41 × 11 cells on 16-cell tiles: three tiles across.
fn strip() -> NavigationGraph {
    NavigationGraph::new_tiled([0.0, 40.0, 0.0, 10.0], 1.0, 16)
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
    assert!(g.remove_tile((1, 0)));
    let gone = g.poly_log.since(epoch).expect("logged");
    assert!(gone.contains(&(1, 0)));
    let path = g.calculate_path(Vec3::new(2.0, 0.0, 5.0), Vec3::new(38.0, 0.0, 5.0));
    assert_ne!(path.status, NavPathStatus::Complete);
    g.rebuild_all_polygons();
    let path = g.calculate_path(Vec3::new(2.0, 0.0, 5.0), Vec3::new(38.0, 0.0, 5.0));
    assert_eq!(path.status, NavPathStatus::Complete);
}

#[test]
fn a_cut_border_s_pieces_join_whole_when_they_wrap_past_vertex_0() {
    let to = super::PolyRef {
        tile: (1, 0),
        poly: 0,
    };
    let piece = |edge: usize, z0: f32, z1: f32| super::Portal {
        to,
        edge,
        a: Vec3::new(32.0, 0.0, z0),
        b: Vec3::new(32.0, 0.0, z1),
    };
    // Edges e4, e5, e0 run on along the border; a polygon's portals come out e0 first.
    let found = vec![piece(0, 8.0, 12.0), piece(4, 0.0, 4.0), piece(5, 4.0, 8.0)];
    let open = super::join_pieces(found).expect("one opening");
    assert_eq!((open.a.z, open.b.z), (0.0, 12.0), "all 12 m of it");
}
