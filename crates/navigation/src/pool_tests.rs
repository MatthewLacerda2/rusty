use super::*;
use crate::test_support::{add_box, add_floor, bake_pinned};
use crate::NavigationGraph;
use glam::Vec3;
use rusty_scene::Scene;

fn poly(poly: u16) -> PolyRef {
    PolyRef { tile: (0, 0), poly }
}

fn node(g: f32) -> Node {
    Node {
        g,
        from: Some(poly(9)),
        pos: Vec3::ZERO,
    }
}

#[test]
fn a_new_search_forgets_the_last() {
    let mut pool = NodePool::default();
    pool.set(poly(2), node(5.0));
    pool.begin();
    assert_eq!(pool.g(poly(2)), f32::INFINITY);
    assert_eq!(pool.get(poly(2)), None);
}

#[test]
fn the_corridor_follows_each_node_back_to_the_start() {
    let mut pool = NodePool::default();
    pool.set(
        poly(0),
        Node {
            g: 0.0,
            from: None,
            pos: Vec3::ZERO,
        },
    );
    pool.set(
        poly(1),
        Node {
            from: Some(poly(0)),
            ..node(1.0)
        },
    );
    pool.set(
        poly(2),
        Node {
            from: Some(poly(1)),
            ..node(2.0)
        },
    );
    assert_eq!(pool.corridor(poly(2)), vec![poly(0), poly(1), poly(2)]);
    assert_eq!(pool.tiles().into_iter().collect::<Vec<_>>(), vec![(0, 0)]);
}

fn scene(deck: bool) -> Scene {
    let mut scene = Scene::default();
    add_floor(&mut scene, 0.0, 10.0, 0.0, 10.0);
    add_box(
        &mut scene,
        Vec3::new(4.0, 0.0, 0.0),
        Vec3::new(5.0, 2.5, 7.0),
    );
    add_box(
        &mut scene,
        Vec3::new(7.0, 0.0, 6.0),
        Vec3::new(8.0, 4.0, 7.0),
    );
    if deck {
        add_box(
            &mut scene,
            Vec3::new(1.0, 3.0, 7.0),
            Vec3::new(3.0, 3.1, 10.0),
        );
    }
    scene
}

fn level(deck: bool) -> NavigationGraph {
    bake_pinned(&mut scene(deck))
}

const QUERIES: [((f32, f32), (f32, f32)); 6] = [
    ((0.5, 0.5), (9.5, 0.5)),
    ((9.5, 9.5), (0.5, 0.5)),
    ((2.0, 9.0), (8.0, 2.0)),
    ((0.5, 0.5), (7.5, 6.5)),
    ((3.0, 3.0), (3.0, 3.0)),
    ((6.0, 1.0), (6.5, 1.5)),
];

fn run(g: &NavigationGraph, order: impl Iterator<Item = usize>) -> Vec<(usize, String)> {
    let mut out: Vec<_> = order
        .map(|i| {
            let ((ax, az), (bx, bz)) = QUERIES[i];
            let p = g.calculate_path(Vec3::new(ax, 0.0, az), Vec3::new(bx, 0.0, bz));
            let bits: Vec<_> = p
                .corners
                .iter()
                .map(|c| c.to_array().map(f32::to_bits))
                .collect();
            (i, format!("{:?} {bits:?}", p.status))
        })
        .collect();
    out.sort_by_key(|(i, _)| *i);
    out
}

#[test]
fn reused_pool_gives_the_same_paths_in_any_order() {
    let n = QUERIES.len();
    let fresh: Vec<_> = (0..n)
        .flat_map(|i| run(&level(true), std::iter::once(i)))
        .collect();
    let partial = fresh.iter().any(|(_, s)| s.starts_with("Partial"));
    assert!(partial, "the pillar's query is partial: {fresh:?}");
    let g = level(true);
    assert_eq!(run(&g, 0..n), fresh, "forward order");
    assert_eq!(run(&g, (0..n).rev()), fresh, "reverse order");

    let mut grown = level(false);
    let before = grown.polygon_count();
    run(&grown, 0..n);
    let mut deck = scene(true);
    bake_pinned(&mut deck);
    grown.bake(&deck);
    assert!(grown.polygon_count() > before, "the rebake grew the mesh");
    assert_eq!(run(&grown, (0..n).rev()), fresh, "after a growing rebake");
}
