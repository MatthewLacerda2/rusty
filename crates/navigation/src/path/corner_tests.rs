//! A walk at an inside corner: it stops at the wall, never through it onto a polygon that only
//! shares the corner's vertex.

use glam::Vec3;

use crate::{NavSpan, NavigationGraph, ALL_AREAS};

/// An arm across z ≥ 8 and a leg at x ≤ 3; the tile border squares the leg's polygon off at
/// the corner. `o` moves it off the origin.
fn ell(o: f32) -> NavigationGraph {
    let mut g = NavigationGraph::new(o, o + 15.0, o, o + 15.0, 1.0);
    g.tiles = crate::grid::TileGrid::new(g.tiles.origin, g.width, g.height, 8);
    let flat = NavSpan {
        y: 0.0,
        ceiling: f32::INFINITY,
        area: crate::WALKABLE_AREA,
        surface: crate::Surface::FLAT,
    };
    let all = crate::CellRect::all(&g);
    let mut cols = crate::bake::Columns::with_capacity(all.cells());
    for gz in 0..g.height as i32 {
        for gx in 0..g.width as i32 {
            let open = gz >= 8 || gx <= 3;
            cols.push_column(open.then_some(flat));
        }
    }
    g.spans.clear();
    g.splice(all, &cols);
    g.rebuild_all_polygons();
    g
}

#[test]
fn a_raycast_across_an_inside_corner_hits_the_wall() {
    let g = ell(0.0);
    let (from, to) = (Vec3::new(1.0, 0.0, 1.0), Vec3::new(14.0, 0.0, 14.0));
    assert!(g.poly_under(from).is_some() && g.poly_under(to).is_some());
    let walk = g.raycast_masked(from, to, ALL_AREAS).expect("on the mesh");
    assert!(walk.hit, "through the wall to {}", walk.position);
    assert!(
        walk.position.x < 4.0,
        "stops at the leg's east wall: {}",
        walk.position
    );
}

/// Pushed at `angle` below east into the leg's bottom-right corner.
fn pushed_into_the_corner(g: &NavigationGraph, o: f32, angle: f32) {
    let push = Vec3::new(angle.cos(), 0.0, -angle.sin()) * 0.31;
    let mut at = Vec3::new(o + 3.0, 0.0, o);
    let mut on = g.poly_under(at).expect("on the mesh");
    for _ in 0..120 {
        (at, on) = g.move_along_surface(on, at, push);
        assert_eq!(g.poly_under(at), Some(on), "slid off the mesh at {at}");
    }
    let leg = g.corners(on);
    let corner = leg.slice().iter().copied();
    let corner = corner.max_by(|a, b| (a.x - a.z).total_cmp(&(b.x - b.z)));
    let corner = corner.expect("a polygon");
    assert!(at.distance(corner) < 0.01, "worked into the corner: {at}");
    let (away, _) = g.move_along_surface(on, at, Vec3::new(-0.2, 0.0, 0.2));
    assert!(
        away.distance(at) > 0.1,
        "moves out of it again: {at} → {away}"
    );
}

#[test]
fn an_agent_pushed_into_an_inside_corner_stays_on_the_mesh() {
    for o in [0.0, 123.37, 1000.0] {
        let g = ell(o);
        for k in 0..30 {
            pushed_into_the_corner(&g, o, 0.1 + k as f32 * 0.05);
        }
    }
}

#[test]
fn a_point_a_rounding_outside_an_edge_lies_on_it_far_from_the_origin() {
    let mut c = crate::poly::Corners {
        at: [Vec3::ZERO; crate::polymesh::MAX_POLY_VERTS],
        n: 0,
    };
    let square = [
        (1000.0, 1000.0),
        (1000.0, 1001.0),
        (1001.0, 1001.0),
        (1001.0, 1000.0),
    ];
    for (i, &(x, z)) in square.iter().enumerate() {
        c.at[i] = Vec3::new(x, 0.0, z);
    }
    c.n = 4;
    let ulp = |x: f32| f32::from_bits(x.to_bits() + 1);
    assert!(c.contains(Vec3::new(ulp(ulp(1001.0)), 0.0, 1000.5)));
    assert!(!c.contains(Vec3::new(1001.01, 0.0, 1000.5)));
}
