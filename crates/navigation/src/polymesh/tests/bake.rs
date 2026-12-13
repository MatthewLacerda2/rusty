use glam::Vec3;

use super::{baked, floored, polygons};
use crate::test_support::add_box;
use crate::TILE_EDGE;

/// Boxes over tile borders and corners, at several heights.
fn cluttered() -> rusty_scene::Scene {
    let mut scene = floored(24.0, 24.0);
    for (x, z, top) in [
        (7.0, 3.0, 1.0),
        (14.5, 7.5, 0.2),
        (3.0, 15.0, 2.0),
        (15.0, 15.5, 0.3),
    ] {
        add_box(
            &mut scene,
            Vec3::new(x, 0.0, z),
            Vec3::new(x + 2.5, top, z + 1.7),
        );
    }
    scene
}

#[test]
fn neighbouring_tiles_portals_cover_every_border_edge_they_share() {
    let g = baked(&cluttered());
    let mut edges = 0;
    for r in g.poly_refs() {
        let Some((m, p)) = g.poly(r) else { continue };
        let n = p.count as usize;
        let portals = g.portals(r);
        for e in 0..n {
            if p.neis[e] & TILE_EDGE == 0 || p.neis[e] == crate::NO_NEIGHBOUR {
                continue;
            }
            let w = |i: usize| m.world(m.verts[p.verts[i] as usize]);
            let (a, b) = (w(e), w((e + 1) % n));
            let covered: f32 = (portals.iter().filter(|q| q.edge == e))
                .map(|q| q.a.distance(q.b))
                .sum();
            assert!(
                (covered - a.distance(b)).abs() < 0.01,
                "tile {:?}: border edge {a} → {b} is covered {covered} m",
                r.tile
            );
            edges += 1;
        }
    }
    assert!(edges > 20, "the level crosses tile borders: {edges}");
}

#[test]
fn the_same_input_bakes_the_same_polygons() {
    let scene = cluttered();
    let (a, b) = (baked(&scene), baked(&scene));
    let bits = |g: &crate::NavigationGraph| format!("{:?}", g.polygon_tiles().collect::<Vec<_>>());
    assert_eq!(bits(&a), bits(&b));
    assert!(a.polygon_count() > a.tile_count());
    assert!(polygons(&a)
        .iter()
        .all(|(_, ps)| ps.iter().all(|p| (3..=6).contains(&p.len()))));
}
