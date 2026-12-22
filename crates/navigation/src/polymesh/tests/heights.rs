use glam::{Quat, Vec2, Vec3};

use super::{baked, floored};
use crate::polymesh::STAND_TOLERANCE;
use crate::test_support::{add_box, add_rotated_box};
use crate::{NavigationGraph, SpanRef, TilePolyMesh};
use rusty_scene::Scene;

/// Whether polygon `p` leaves the surface of `s` anywhere on the cell's quarter-cell lattice,
/// asked of the mesh point by point.
fn sampled(m: &TilePolyMesh, p: usize, g: &crate::SpanGrid, s: SpanRef) -> bool {
    let (c, half) = (g.cell_center(s.gx, s.gz), 0.5 * g.grid_spacing);
    let steps = [-1.0, -0.5, 0.0, 0.5, 1.0];
    steps.iter().any(|dx| {
        steps.iter().any(|dz| {
            let q = m.closest_point(p, Vec3::new(c.x + dx * half, 0.0, c.z + dz * half));
            Vec2::new(q.x - c.x, q.z - c.z).length() <= half * std::f32::consts::SQRT_2 + 1e-4
                && (q.y - g.surface_y(s, q.x, q.z)).abs() > STAND_TOLERANCE
        })
    })
}

/// A curb, a kerbside plank, a ramp across the grid's axes and a shallow dish of slabs.
fn uneven() -> Scene {
    let mut scene = floored(24.0, 24.0);
    add_box(
        &mut scene,
        Vec3::new(2.0, 0.0, 3.0),
        Vec3::new(9.3, 0.15, 21.0),
    );
    add_box(
        &mut scene,
        Vec3::new(11.0, 0.0, 2.0),
        Vec3::new(20.0, 0.008, 4.4),
    );
    let turn = Quat::from_rotation_y(0.5) * Quat::from_rotation_z(0.2);
    let ramp = Vec3::new(8.0, 0.4, 5.0);
    add_rotated_box(&mut scene, Vec3::new(16.0, 0.3, 13.0), ramp, turn, true);
    for i in 0..4 {
        let (r, y) = (4.0 - i as f32, 0.02 * (i + 1) as f32);
        let at = Vec3::new(6.0, 0.15, 12.0);
        add_box(
            &mut scene,
            at - Vec3::new(r, 0.1, r),
            at + Vec3::new(r, y, r),
        );
    }
    scene
}

#[test]
fn a_kept_cell_is_one_the_whole_lattice_finds_off_the_polygon() {
    let scene = uneven();
    let g = baked(&scene);
    let spans = g.baked_spans(&scene);
    let (mut kept, mut level) = (0, 0);
    for (key, m) in g.polygon_tiles() {
        let side = g.tile_side();
        for s in spans.span_refs() {
            let (x, z) = (s.gx + g.tiles.origin.0, s.gz + g.tiles.origin.1);
            if (x.div_euclid(side), z.div_euclid(side)) != key || !single(&spans, s) {
                continue;
            }
            let cell = (z.rem_euclid(side) * side + x.rem_euclid(side)) as u32;
            for p in 0..m.polys.len() {
                let held = m
                    .heights
                    .iter()
                    .any(|h| (h.poly, h.cell) == (p as u16, cell));
                // A cell of another polygon's region is that polygon's to keep.
                assert!(
                    !held || sampled(m, p, &spans, s),
                    "{key:?} {p} {s:?}: kept, level"
                );
                let own = owner(&g, &spans, s) == Some((key, p));
                assert!(
                    held || !own || !sampled(m, p, &spans, s),
                    "{key:?} {p} {s:?}: lost"
                );
                kept += u32::from(held);
                level += u32::from(own && !held);
            }
        }
    }
    assert!(kept > 100 && level > 100, "{kept} kept, {level} level");
}

fn single(g: &crate::SpanGrid, s: SpanRef) -> bool {
    g.span_range(s.gx, s.gz).len() == 1
}

fn owner(
    g: &NavigationGraph,
    spans: &crate::SpanGrid,
    s: SpanRef,
) -> Option<(crate::TileKey, usize)> {
    let r = g.poly_under(spans.span_world(s))?;
    Some((r.tile, r.poly as usize))
}
