use glam::Vec3;

use crate::test_support::{add_box, add_floor, bake_pinned_spans as bake_pinned};
use rusty_scene::Scene;

fn floor_and_block() -> Scene {
    let mut scene = Scene::new();
    add_floor(&mut scene, 0.0, 10.0, 0.0, 10.0);
    add_box(
        &mut scene,
        Vec3::new(6.0, 0.0, 6.0),
        Vec3::new(9.0, 3.0, 9.0),
    );
    scene
}

#[test]
fn a_block_top_is_not_reachable_from_the_floor() {
    let mut scene = floor_and_block();
    let g = bake_pinned(&mut scene);
    let reach = g.nav.reachable_spans(&g, &[]);
    let top = g
        .span_under(Vec3::new(7.5, 3.0, 7.5))
        .expect("the top is walkable");
    let floor = g.span_under(Vec3::new(2.0, 0.0, 2.0)).expect("the floor");
    assert!(reach[floor.index as usize], "the largest area is reachable");
    assert!(!reach[top.index as usize], "the block top is an island");
}

#[test]
fn an_actor_start_adds_its_area_to_the_main_floor() {
    let mut scene = floor_and_block();
    let g = bake_pinned(&mut scene);
    let reach = g.nav.reachable_spans(&g, &[Vec3::new(7.5, 3.1, 7.5)]);
    let top = g.span_under(Vec3::new(7.5, 3.0, 7.5)).unwrap();
    let floor = g.span_under(Vec3::new(2.0, 0.0, 2.0)).unwrap();
    assert!(reach[top.index as usize], "an actor starts there");
    assert!(
        reach[floor.index as usize],
        "the main floor is always seeded"
    );
}

#[test]
fn a_small_pocket_below_does_not_make_the_floor_a_top() {
    let mut scene = floor_and_block();
    add_box(
        &mut scene,
        Vec3::new(1.0, -3.1, 1.0),
        Vec3::new(3.0, -3.0, 3.0),
    );
    let g = bake_pinned(&mut scene);
    let reach = g.nav.reachable_spans(&g, &[]);
    let nook = g.span_under(Vec3::new(2.0, -3.0, 2.0)).expect("the nook");
    let floor = g.span_under(Vec3::new(5.0, 0.0, 2.0)).unwrap();
    let top = g.span_under(Vec3::new(7.5, 3.0, 7.5)).unwrap();
    assert!(reach[floor.index as usize], "the floor is the main floor");
    assert!(!reach[top.index as usize], "the block top is not");
    assert!(!reach[nook.index as usize], "the sealed nook is not");
}

#[test]
fn nothing_walkable_reaches_nothing() {
    let scene = Scene::new();
    let g = crate::NavigationGraph::from_scene(&scene);
    let spans = g.baked_spans(&scene);
    assert!(g.reachable_spans(&spans, &[Vec3::ZERO]).iter().all(|r| !r));
}
