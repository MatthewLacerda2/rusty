//! A border running over a ramp and a landing still joins where both sides can step across.

use glam::{Quat, Vec3};

use super::baked;
use crate::test_support::{add_box, add_floor, add_rotated_box};
use crate::{NavPathStatus, SpanRef};
use rusty_scene::Scene;

/// A ramp rising 3 m along +z (z = 4 to 10), then a landing, over the border at x = 32 m; a pillar
/// in tile 0 only splits its region at the crest, off the cut lattice.
fn ramp_and_landing() -> Scene {
    let mut scene = Scene::new();
    add_floor(&mut scene, 24.0, 40.0, 0.0, 4.0);
    let angle = (3.0f32 / 6.0).atan();
    add_rotated_box(
        &mut scene,
        Vec3::new(32.0, 1.5 - 0.05 / angle.cos(), 7.0),
        Vec3::new(16.0, 0.1, 6.0 / angle.cos()),
        Quat::from_rotation_x(-angle),
        true,
    );
    add_box(
        &mut scene,
        Vec3::new(24.0, 2.9, 10.0),
        Vec3::new(40.0, 3.0, 36.0),
    );
    add_box(
        &mut scene,
        Vec3::new(26.0, 3.0, 10.5),
        Vec3::new(31.0, 5.0, 12.0),
    );
    scene
}

#[test]
fn a_border_over_a_ramp_and_landing_joins_where_both_sides_can_step() {
    let g = baked(&ramp_and_landing());
    let tile = |p: Vec3| g.tile_of(g.world_to_grid(p).0, g.world_to_grid(p).1);
    for z in [2.0, 7.0, 9.5, 14.0, 30.0] {
        let y = (z - 4.0f32).clamp(0.0, 6.0) * 0.5;
        let (a, b) = (Vec3::new(28.0, y, z), Vec3::new(36.0, y, z));
        assert_ne!(tile(a), tile(b), "two tiles");
        let path = g.calculate_path(a, b);
        assert_eq!(
            path.status,
            NavPathStatus::Complete,
            "across the border at z = {z}"
        );
        let len = crate::path_length(&path.corners);
        assert!(
            len < 8.05,
            "across the border at z = {z} is straight (8 m): {len} m"
        );
    }
}

#[test]
fn every_border_cell_pair_the_spans_join_has_a_portal_over_it() {
    let scene = ramp_and_landing();
    let (g, grid) = (baked(&scene), baked(&scene).baked_spans(&scene));
    let gb = (1..grid.width)
        .find(|&gx| g.tile_of(gx - 1, 0) != g.tile_of(gx, 0))
        .expect("a tile border");
    let (ga, x) = (gb - 1, grid.cell_center(gb, 0).x - 0.5 * grid.grid_spacing);
    assert!(
        (x - 32.0).abs() < 1.0,
        "the border runs over the ramp: x = {x}"
    );
    let (ta, tb) = (g.tile_of(ga, 0).0, g.tile_of(gb, 0).0);
    let portals: Vec<_> = (g.poly_refs().filter(|r| r.tile.0 == ta))
        .flat_map(|r| g.portals(r))
        .filter(|p| p.to.tile.0 == tb)
        .collect();
    let mut pairs = 0;
    for gz in 0..grid.height {
        for index in grid.span_range(ga, gz) {
            let s = SpanRef {
                gx: ga,
                gz,
                index: index as u32,
            };
            if grid.link_to(s, gb, gz).is_none() {
                continue;
            }
            let z = grid.cell_center(ga, gz).z;
            let y = grid.surface_y(s, x, z);
            let over = portals.iter().any(|p| {
                let (lo, hi) = (p.a.z.min(p.b.z), p.a.z.max(p.b.z));
                let t = if hi > lo {
                    (z - p.a.z) / (p.b.z - p.a.z)
                } else {
                    0.0
                };
                let at = p.a.y + (p.b.y - p.a.y) * t.clamp(0.0, 1.0);
                lo - 1e-3 <= z && z <= hi + 1e-3 && (at - y).abs() <= g.max_step
            });
            assert!(over, "no portal over the border at z = {z}, y = {y}");
            pairs += 1;
        }
    }
    assert!(pairs > 100, "the border is walked: {pairs} cell pairs");
}
