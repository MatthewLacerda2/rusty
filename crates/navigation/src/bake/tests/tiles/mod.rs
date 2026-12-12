mod arena;
mod grow;
mod reframe;

use glam::Vec3;

use super::super::super::test_support::{add_box, add_floor, assert_same_mesh};
use super::super::super::{NavPathStatus, NavigationGraph, OffMeshLinkKind};
use rusty_scene::Scene;

pub(super) fn baked(scene: &Scene) -> NavigationGraph {
    let mut g = NavigationGraph::from_scene(scene);
    g.bake(scene);
    g
}

pub(super) fn links(g: &NavigationGraph) -> Vec<String> {
    g.offmesh_links().map(|l| format!("{l:?}")).collect()
}

/// An open floor across the border between tiles 0 and 1 at x = 32 m.
fn strip() -> Scene {
    let mut scene = Scene::new();
    add_floor(&mut scene, 0.0, 64.0, 0.0, 10.0);
    scene
}

#[test]
fn an_agent_crosses_a_tile_border_on_a_straight_path() {
    let g = baked(&strip());
    let (from, to) = (Vec3::new(10.0, 0.0, 5.0), Vec3::new(54.0, 0.0, 5.0));
    let (a, b) = (g.world_to_grid(from), g.world_to_grid(to));
    assert_ne!(g.tile_of(a.0, a.1), g.tile_of(b.0, b.1), "two tiles");
    let path = g.calculate_path(from, to);
    assert_eq!(path.status, NavPathStatus::Complete);
    assert_eq!(path.corners, vec![from, to], "no corner at the border");
}

#[test]
fn a_generated_drop_link_spans_two_tiles() {
    let mut scene = Scene::new();
    scene.nav_settings.drop_height = 2.0;
    add_floor(&mut scene, 16.0, 48.0, 0.0, 10.0);
    add_box(
        &mut scene,
        Vec3::new(16.0, 0.0, 0.0),
        Vec3::new(31.6, 1.5, 10.0),
    );
    let g = baked(&scene);
    let tile = |e: crate::LinkEnd| g.tile_of(e.gx, e.gz);
    let across = g
        .offmesh_links()
        .filter(|l| l.kind == OffMeshLinkKind::Drop);
    assert!(
        across.into_iter().any(|l| tile(l.from) != tile(l.to)),
        "a drop from the deck in one tile to the floor in the next"
    );
    let path = g.calculate_path(Vec3::new(20.0, 1.5, 5.0), Vec3::new(44.0, 0.0, 5.0));
    assert_eq!(path.status, NavPathStatus::Complete);
    assert!(!path.links.is_empty(), "it takes the drop");
    scene.nav_settings.tile_size = 1024.0;
    assert_eq!(
        links(&g),
        links(&baked(&scene)),
        "the links a whole-grid bake makes"
    );
}

#[test]
fn removing_a_tile_leaves_its_neighbours_walkable_up_to_the_border() {
    let mut g = baked(&strip());
    let cells = |g: &NavigationGraph| {
        let x = (0..g.width).filter(|&gx| g.tile_of(gx, 0).0 == 0);
        let column = |gx| (0..g.height).map(move |gz| g.spans_at(gx, gz).to_vec());
        x.flat_map(column).collect::<Vec<_>>()
    };
    let kept = cells(&g);
    let (gx, gz) = g.world_to_grid(Vec3::new(40.0, 0.0, 5.0));
    assert!(g.remove_tile(g.tile_of(gx, gz)), "the tile held spans");
    assert!(g.spans_at(gx, gz).is_empty());
    assert_eq!(cells(&g), kept, "tile 0 is untouched");
    let edge = Vec3::new(31.75, 0.0, 5.0);
    assert_eq!(
        g.tile_of(g.world_to_grid(edge).0, 0).0,
        0,
        "the last column of tile 0"
    );
    let to_edge = g.calculate_path(Vec3::new(5.0, 0.0, 5.0), edge);
    assert_eq!(to_edge.status, NavPathStatus::Complete);
    assert_eq!(
        to_edge.corners.last(),
        Some(&edge),
        "walkable up to the border"
    );
    let past = g.calculate_path(Vec3::new(5.0, 0.0, 5.0), Vec3::new(40.0, 0.0, 5.0));
    assert_ne!(past.status, NavPathStatus::Complete, "nothing past it");
}
