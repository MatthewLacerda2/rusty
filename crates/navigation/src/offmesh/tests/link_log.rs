//! A link change alone (no polygon moved) reaches the island map and held searches.

use glam::Vec3;

use super::super::super::Rebake;
use super::*;
use crate::request::islands::UNREACHABLE_SEARCH_NODES as ISLAND;
use crate::PolyRef;

/// The ladder's foot on the floor and the roof it climbs to.
fn ends(g: &NavigationGraph) -> (PolyRef, PolyRef) {
    let foot = g.snap(Vec3::new(8.0, 0.0, 5.0)).expect("the floor");
    let roof = g.snap(Vec3::new(15.0, 4.0, 5.0)).expect("the roof");
    (foot, roof)
}

/// Syncs `edit` over a graph baked with the ladder; whether a search held at its foot is stale.
fn held_search_after<R>(
    scene: &mut Scene,
    edit: impl FnOnce(&mut Scene) -> R,
) -> (NavigationGraph, bool) {
    let mut g = baked(scene);
    let (foot, _) = ends(&g);
    let (key, reached) = (g.query_key(), [foot.tile].into_iter().collect());
    edit(scene);
    assert!(matches!(g.sync(scene), Rebake::Incremental(_)));
    let stale = !g.untouched(key, &reached);
    (g, stale)
}

#[test]
fn a_link_added_alone_reaches_the_islands_and_held_searches() {
    let (mut scene, ladder) = super::ladder();
    let link = scene.world.offmesh_link_mut(ladder).map(|l| l.clone());
    scene.world.set_offmesh_link(ladder, None);
    let g = baked(&scene);
    let (foot, roof) = ends(&g);
    assert_eq!(g.search_cap(foot, roof), ISLAND, "no way up yet");
    let (g, stale) = held_search_after(&mut scene, |s| s.world.set_offmesh_link(ladder, link));
    assert_ne!(
        g.search_cap(foot, roof),
        ISLAND,
        "the ladder joins the roof"
    );
    assert!(stale, "a search held at its foot starts afresh");
}

#[test]
fn a_link_removed_alone_reaches_the_islands_and_held_searches() {
    let (mut scene, ladder) = super::ladder();
    let (g, stale) = held_search_after(&mut scene, |s| s.world.set_offmesh_link(ladder, None));
    let (foot, roof) = ends(&g);
    assert_eq!(g.search_cap(foot, roof), ISLAND, "the roof is cut off");
    assert!(stale, "a search held at its foot starts afresh");
}

#[test]
fn a_link_deactivated_alone_reaches_the_islands_and_held_searches() {
    let (mut scene, ladder) = super::ladder();
    let (g, stale) = held_search_after(&mut scene, |s| {
        s.world.set_active(ladder, false);
    });
    let (foot, roof) = ends(&g);
    assert_eq!(g.search_cap(foot, roof), ISLAND, "the roof is cut off");
    assert!(stale, "a search held at its foot starts afresh");
}

#[test]
fn a_link_cost_change_alone_reaches_held_searches() {
    let (mut scene, ladder) = super::ladder();
    let (_, stale) = held_search_after(&mut scene, |s| {
        s.world
            .offmesh_link_mut(ladder)
            .expect("a link")
            .cost_override = 50.0;
    });
    assert!(stale, "a search held on the old cost starts afresh");
}

#[test]
fn a_link_area_change_alone_reaches_held_searches() {
    let (mut scene, ladder) = super::ladder();
    let (_, stale) = held_search_after(&mut scene, |s| {
        s.world.offmesh_link_mut(ladder).expect("a link").area = 3;
    });
    assert!(stale, "a search held on the old area starts afresh");
}
