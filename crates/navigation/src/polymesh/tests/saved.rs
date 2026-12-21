use glam::Vec3;

use super::{baked, floored};
use crate::test_support::{add_box, move_to};
use crate::NavigationGraph;

fn all(g: &NavigationGraph) -> String {
    format!("{:?}", g.polygon_tiles().collect::<Vec<_>>())
}

fn level() -> (rusty_scene::Scene, u32) {
    let mut scene = floored(24.0, 16.0);
    add_box(
        &mut scene,
        Vec3::new(7.0, 0.0, 3.0),
        Vec3::new(9.5, 1.0, 5.0),
    );
    let id = add_box(
        &mut scene,
        Vec3::new(18.0, 0.0, 10.0),
        Vec3::new(20.0, 2.0, 12.0),
    );
    (scene, id)
}

#[test]
fn a_restore_gives_the_polygons_a_bake_gives() {
    let (scene, _) = level();
    let bytes = NavigationGraph::from_scene(&scene).bake_to_bytes(&scene);
    let mut g = NavigationGraph::from_scene(&scene);
    assert_eq!(g.restore(&scene, &bytes), Ok(0));
    assert_eq!(all(&g), all(&baked(&scene)));
}

#[test]
fn a_restore_with_one_stale_tile_keeps_the_current_ones_and_matches_a_bake() {
    let (mut scene, id) = level();
    let bytes = NavigationGraph::from_scene(&scene).bake_to_bytes(&scene);
    move_to(&mut scene, id, Vec3::new(19.5, 1.0, 11.5));
    let mut g = NavigationGraph::from_scene(&scene);
    let stale = g.restore(&scene, &bytes).expect("most tiles still match");
    assert!(
        stale > 0 && stale < g.tile_count(),
        "{stale} of {}",
        g.tile_count()
    );
    assert_eq!(all(&g), all(&baked(&scene)));
}

#[test]
fn a_polygon_naming_a_missing_vertex_is_refused() {
    let (scene, _) = level();
    let bytes = NavigationGraph::from_scene(&scene).bake_to_bytes(&scene);
    let g = baked(&scene);
    let last = g.polygon_tiles().last().expect("a tile").1;
    // The last tile's detail triangles, its detail vertices, then its last polygon's two counts.
    let tail = last.detail_tris.len() * 3 + last.detail_verts.len() * 12 + 2;
    let p = last.polys.last().expect("a polygon");
    let first_index = bytes.len() - tail - 4 * p.count as usize;
    let mut bad = bytes.clone();
    bad[first_index..first_index + 2].copy_from_slice(&u16::MAX.to_le_bytes());
    let mut fresh = NavigationGraph::from_scene(&scene);
    assert!(fresh.restore(&scene, &bad).is_err());
    assert!(
        fresh.restore(&scene, &bytes).is_ok(),
        "the patch alone was refused"
    );
}
