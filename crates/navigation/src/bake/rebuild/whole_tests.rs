use glam::Vec3;

use crate::bake::CellRect;
use crate::test_support::{add_box, add_floor};
use crate::NavigationGraph;
use rusty_scene::Scene;

#[test]
fn tile_by_tile_makes_what_one_piece_does() {
    let mut scene = Scene::new();
    add_floor(&mut scene, -30.0, 30.0, -30.0, 30.0);
    // Boxes across the tiles' edges, for erosion to reach over.
    for k in -12..12 {
        let at = Vec3::new(k as f32 * 2.3, 0.0, k as f32 * 1.7);
        add_box(&mut scene, at, at + Vec3::new(1.5, 1.0, 1.5));
    }
    let mut nav = NavigationGraph::new(0.0, 1.0, 0.0, 1.0, 1.0);
    nav.bake(&scene);
    let all = CellRect::all(&nav);
    let one = nav.sources_over(&scene, vec![all]).scratch(&mut |_| {});
    let tiled = nav.spans_by_tile(&scene);
    assert!(tiled.tile_keys().len() >= 4, "several tiles");
    assert!(tiled.span_count() > 1000, "a floor");
    assert!(
        tiled.columns(all) == one.eroded.columns(all),
        "spans differ"
    );
}
