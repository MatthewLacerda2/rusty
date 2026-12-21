use std::collections::BinaryHeap;

use glam::Vec3;

use super::super::super::super::test_support::{add_box, add_floor, assert_same_spans};
use super::super::super::super::{NavPathStatus, NavigationGraph, SpanRef};
use super::{baked, links};
use rusty_scene::Scene;

/// Dust2-sized: 200 m square at the default 0.25 m cells, blocks scattered over tile borders and
/// a deck 1.5 m up crossing one, with drops off its sides.
fn arena(tile_size: f32) -> Scene {
    let mut scene = Scene::new();
    scene.nav_settings.tile_size = tile_size;
    scene.nav_settings.drop_height = 2.0;
    add_floor(&mut scene, -100.0, 100.0, -100.0, 100.0);
    for i in 0..48 {
        let (x, z) = ((i * 37 % 180) as f32 - 90.0, (i * 53 % 180) as f32 - 90.0);
        let top = 0.6 + (i % 3) as f32;
        add_box(
            &mut scene,
            Vec3::new(x, 0.0, z),
            Vec3::new(x + 3.0, top, z + 2.0),
        );
    }
    add_box(
        &mut scene,
        Vec3::new(20.0, 0.0, -10.0),
        Vec3::new(40.0, 1.5, 30.0),
    );
    scene
}

#[test]
fn a_tiled_bake_answers_every_path_query_about_as_the_whole_grid_bake_does() {
    let (small, big) = (arena(32.0), arena(1024.0));
    let (tiled, whole) = (baked(&small), baked(&big));
    assert!(tiled.tile_count() > 30, "{} tiles", tiled.tile_count());
    assert_eq!(
        whole.tile_count(),
        4,
        "the four tiles meeting at the origin hold it all"
    );
    assert_same_spans(&tiled.baked_spans(&small), &whole.baked_spans(&big));
    assert_eq!(links(&tiled), links(&whole));
    let points = [
        Vec3::new(-95.0, 0.0, -95.0),
        Vec3::new(95.0, 0.0, 95.0),
        Vec3::new(30.0, 1.5, 10.0),
        Vec3::new(-31.9, 0.0, 32.1),
        Vec3::new(64.2, 0.0, -63.8),
        Vec3::new(0.0, 0.0, 0.0),
    ];
    for &a in &points {
        for &b in &points {
            let (t, w) = (tiled.calculate_path(a, b), whole.calculate_path(a, b));
            assert_eq!(t.status, w.status, "{a} -> {b}");
            let (lt, lw) = (
                crate::path_length(&t.corners),
                crate::path_length(&w.corners),
            );
            let complete = t.status == NavPathStatus::Complete;
            assert!(
                !complete || (lt - lw).abs() <= 0.10 * lw.max(lt),
                "{a} -> {b}: {lt} vs {lw}"
            );
            let off = |p: &crate::NavPath| p.corners.last().map_or(0.0, |e| e.distance(b));
            assert!(
                (off(&t) - off(&w)).abs() <= 0.5,
                "{a} -> {b}: as near the goal"
            );
        }
    }
}

/// Metres to each span, octile over cells and along links: the span path polygons replace.
fn span_lengths(g: &NavigationGraph, s: &crate::SpanGrid, from: Vec3) -> Vec<f32> {
    let mut dist = vec![f32::INFINITY; s.spans.len()];
    let Some(start) = s.span_under(from) else {
        return dist;
    };
    let mut links: Vec<(usize, SpanRef, f32)> = Vec::new();
    let span = |e: crate::LinkEnd| {
        let index = (s.span_range(e.gx, e.gz).start + e.layer as usize) as u32;
        SpanRef {
            gx: e.gx,
            gz: e.gz,
            index,
        }
    };
    for l in g.offmesh_links() {
        let (a, b, len) = (span(l.from), span(l.to), l.start.distance(l.end));
        links.push((a.index as usize, b, len));
        if l.bidirectional {
            links.push((b.index as usize, a, len));
        }
    }
    let key = |d: f32, r: SpanRef| (std::cmp::Reverse(d.to_bits()), r.index, r.gx, r.gz);
    let mut open = BinaryHeap::from([key(0.0, start)]);
    dist[start.index as usize] = 0.0;
    while let Some((std::cmp::Reverse(d), index, gx, gz)) = open.pop() {
        let (d, here) = (f32::from_bits(d), SpanRef { gx, gz, index });
        if d > dist[index as usize] {
            continue;
        }
        let steps = (-1..=1).flat_map(|dx| (-1..=1).map(move |dz| (dx, dz)));
        let walks = steps.filter_map(|(dx, dz)| s.neighbour(here, dx, dz).filter(|n| *n != here));
        let walks = walks.map(|n| (n, s.span_world(here).distance(s.span_world(n))));
        let jumps = links
            .iter()
            .filter(|l| l.0 == index as usize)
            .map(|l| (l.1, l.2));
        for (n, len) in walks.chain(jumps).collect::<Vec<_>>() {
            if d + len < dist[n.index as usize] {
                dist[n.index as usize] = d + len;
                open.push(key(d + len, n));
            }
        }
    }
    dist
}

/// The span path is walkable, so the shortest polygon path is no longer; A\*'s corridor may be off.
#[test]
fn polygon_paths_reach_what_span_paths_reach_on_a_dust2_sized_map() {
    let g = baked(&arena(32.0));
    let grid = g.baked_spans(&arena(32.0));
    let points = [
        Vec3::new(-95.0, 0.0, -95.0),
        Vec3::new(95.0, 0.0, 95.0),
        Vec3::new(30.0, 1.5, 10.0),
        Vec3::new(-31.9, 0.0, 32.1),
        Vec3::new(64.2, 0.0, -63.8),
        Vec3::new(60.0, 0.0, 60.0),
    ];
    for &a in &points {
        let spans = span_lengths(&g, &grid, a);
        for &b in &points {
            let span = spans[grid.span_under(b).expect("on the spans").index as usize];
            let path = g.calculate_path(a, b);
            let complete = path.status == NavPathStatus::Complete;
            assert_eq!(complete, span.is_finite(), "{a} -> {b}");
            let len = crate::path_length(&path.corners);
            assert!(
                !complete || len <= 1.05 * span,
                "{a} -> {b}: {len} m, the spans' {span} m"
            );
        }
    }
}
