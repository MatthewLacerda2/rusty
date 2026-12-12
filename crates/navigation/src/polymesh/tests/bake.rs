use glam::Vec3;

use super::{across, baked, floored, polygons};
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
fn neighbouring_tiles_border_edges_match_vertex_for_vertex() {
    let g = baked(&cluttered());
    let mut edges = 0;
    for (key, m) in g.polygon_tiles() {
        for p in &m.polys {
            let n = p.count as usize;
            for e in 0..n {
                if p.neis[e] & TILE_EDGE == 0 || p.neis[e] == crate::NO_NEIGHBOUR {
                    continue;
                }
                let w = |i: usize| m.world(m.verts[p.verts[i] as usize]);
                let (a, b) = (w(e), w((e + 1) % n));
                assert!(
                    across(&g, key, a, b, p.neis[e] & 3).is_some(),
                    "tile {key:?}: border edge {a} → {b} has no twin"
                );
                edges += 1;
            }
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
