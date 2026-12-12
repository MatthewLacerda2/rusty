use glam::Vec3;

use super::{baked, floored};
use crate::test_support::add_box;

#[test]
fn the_bounds_tree_finds_what_a_scan_finds() {
    let mut scene = floored(8.0, 8.0);
    for i in 0..5 {
        let x = 1.0 + 1.3 * i as f32;
        add_box(
            &mut scene,
            Vec3::new(x, 0.0, 1.0 + 0.7 * i as f32),
            Vec3::new(x + 0.6, 1.0, 7.0 - 0.5 * i as f32),
        );
    }
    let g = baked(&scene);
    let m = g.tile_polygons((0, 0)).expect("one tile");
    assert!(m.polys.len() > 5, "{} polygons", m.polys.len());
    for (lo, hi) in [
        (Vec3::splat(-1.0), Vec3::splat(9.0)),
        (Vec3::new(2.0, -1.0, 2.0), Vec3::new(3.0, 1.0, 4.0)),
    ] {
        let mut found = m.polygons_in(lo, hi);
        found.sort_unstable();
        let scan: Vec<usize> = (0..m.polys.len())
            .filter(|&p| {
                let ws: Vec<Vec3> = m.detail_triangles(p).flatten().collect();
                let (a, b) = ws
                    .iter()
                    .fold((ws[0], ws[0]), |(a, b), &w| (a.min(w), b.max(w)));
                a.cmple(hi).all() && b.cmpge(lo).all()
            })
            .collect();
        assert_eq!(found, scan);
    }
    let (p, q) = m
        .nearest_polygon(Vec3::new(0.5, 0.2, 0.5), Vec3::splat(1.0))
        .expect("near the floor");
    assert!((q - Vec3::new(0.5, 0.0, 0.5)).length() < 1e-5, "{q}");
    assert!(m.closest_point(p, Vec3::new(0.5, 3.0, 0.5)).y.abs() < 1e-5);
    assert_eq!(
        m.nearest_polygon(Vec3::new(4.0, 20.0, 4.0), Vec3::ONE),
        None
    );
}
