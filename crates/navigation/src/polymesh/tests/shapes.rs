use glam::{Quat, Vec3};

use super::{baked, floored, joined, poly_at, polygons, worst_detail_error};
use crate::test_support::{add_box, add_rotated_box};
use crate::{NO_NEIGHBOUR, TILE_EDGE};

#[test]
fn a_flat_floor_is_one_polygon_per_tile() {
    let scene = floored(24.0, 16.0);
    let g = baked(&scene);
    let tiles = polygons(&g);
    assert_eq!(tiles.len(), g.tile_count(), "every tile has its polygons");
    for (key, polys) in &tiles {
        assert_eq!(polys.len(), 1, "tile {key:?}: {polys:?}");
        assert_eq!(polys[0].len(), 4, "a rectangle: {:?}", polys[0]);
        assert!(polys[0].iter().all(|v| v.y == 0.0));
    }
    assert_eq!(worst_detail_error(&g, &scene), 0.0);
    let inner = g.tile_polygons((1, 0)).expect("the middle tile");
    let open = inner.polys[0]
        .neighbours()
        .iter()
        .filter(|&&n| n & TILE_EDGE != 0 && n != NO_NEIGHBOUR);
    assert_eq!(open.count(), 3, "open on its three inner sides");
}

#[test]
fn a_ramp_is_covered_and_its_detail_follows_it() {
    let mut scene = floored(16.0, 16.0);
    let grade = 0.4f32;
    let angle = grade.atan();
    // A slab rising along +x from (2, 0) to (10, 3.2).
    let len = 8.0 / angle.cos();
    let centre = Vec3::new(6.0, 1.6 - 0.05 / angle.cos(), 8.0);
    add_rotated_box(
        &mut scene,
        centre,
        Vec3::new(len, 0.1, 4.0),
        Quat::from_rotation_z(angle),
        true,
    );
    add_box(
        &mut scene,
        Vec3::new(10.0, 0.0, 6.0),
        Vec3::new(14.0, 3.2, 10.0),
    );
    let g = baked(&scene);
    let tol = crate::DETAIL_MAX_ERROR_CELLS * g.grid_spacing;
    assert!(
        worst_detail_error(&g, &scene) <= tol,
        "{} > {tol}",
        worst_detail_error(&g, &scene)
    );
    assert!(
        poly_at(&g, Vec3::new(6.0, 1.6, 8.0), 0.3).is_some(),
        "mid-ramp is covered"
    );
    assert!(
        joined(&g, Vec3::new(1.0, 0.0, 2.0), Vec3::new(12.0, 3.2, 8.0)),
        "the ramp joins the deck to the floor"
    );
}

#[test]
fn stairs_join_floor_to_landing_with_detail_on_every_step() {
    let mut scene = floored(16.0, 16.0);
    let s = &mut scene.nav_settings;
    (s.grid_spacing, s.agent_radius, s.max_step) = (0.25, 0.25, 0.4);
    for i in 0..12 {
        let x = 3.0 + 0.3 * i as f32;
        let top = 0.17 * (i + 1) as f32;
        add_box(
            &mut scene,
            Vec3::new(x, 0.0, 6.0),
            Vec3::new(x + 0.3, top, 10.0),
        );
    }
    add_box(
        &mut scene,
        Vec3::new(6.6, 0.0, 6.0),
        Vec3::new(10.0, 2.04, 10.0),
    );
    let g = baked(&scene);
    let tol = crate::DETAIL_MAX_ERROR_CELLS * g.grid_spacing;
    assert!(
        worst_detail_error(&g, &scene) <= tol,
        "{} > {tol}",
        worst_detail_error(&g, &scene)
    );
    assert!(joined(
        &g,
        Vec3::new(1.0, 0.0, 8.0),
        Vec3::new(8.0, 2.0, 8.0)
    ));
}

#[test]
fn a_bridge_over_a_road_keeps_both_layers_apart() {
    let mut scene = floored(16.0, 16.0);
    add_box(
        &mut scene,
        Vec3::new(-2.0, 3.0, 6.0),
        Vec3::new(18.0, 3.2, 10.0),
    );
    let g = baked(&scene);
    let road = poly_at(&g, Vec3::new(8.0, 0.0, 8.0), 0.5).expect("the road under the bridge");
    let deck = poly_at(&g, Vec3::new(8.0, 3.2, 8.0), 0.5).expect("the deck");
    assert_ne!(road, deck);
    assert!(
        !joined(&g, Vec3::new(8.0, 0.0, 8.0), Vec3::new(8.0, 3.2, 8.0)),
        "no step joins them"
    );
    assert!(
        joined(&g, Vec3::new(1.0, 3.2, 8.0), Vec3::new(15.0, 3.2, 8.0)),
        "the deck crosses tiles"
    );
    assert!(
        joined(&g, Vec3::new(8.0, 0.0, 2.0), Vec3::new(8.0, 0.0, 14.0)),
        "the road passes under"
    );
}
