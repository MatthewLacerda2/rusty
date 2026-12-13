use super::test_support::ground;
use super::*;
use crate::NavSpan;
use glam::Vec3;

fn open(size: f32) -> NavigationGraph {
    NavigationGraph::new(0.0, size, 0.0, size, 1.0)
}

fn raise(g: &mut NavigationGraph, gx: i32, gz: i32, y: f32) {
    let span = NavSpan {
        y,
        ceiling: f32::INFINITY,
        area: crate::WALKABLE_AREA,
        surface: crate::Surface::FLAT,
    };
    g.set_column(gx, gz, &[span]);
}

#[test]
fn next_step_is_the_next_corner() {
    let mut g = open(10.0);
    for gz in 0..=6 {
        raise(&mut g, 5, gz, 5.0); // a wall at x = 5 up to z = 6
    }
    let step = g.get_next_path_step(Vec3::ZERO, Vec3::new(10.0, 0.0, 0.0));
    assert!(
        step.z >= 6.5 && step.x <= 4.5 + 1e-4,
        "turns at the wall's end, got {step}"
    );
}

#[test]
fn an_open_floor_is_one_polygon_and_one_straight_run() {
    let g = open(5.0);
    let (a, b) = (Vec3::ZERO, Vec3::new(3.0, 0.0, 2.0));
    let corridor = g.path_between(a, b).expect("a path");
    assert_eq!(corridor.len(), 1, "start and goal share the polygon");
    assert_eq!(g.calculate_path(a, b).corners, vec![a, b]);
}

/// The boundary at exactly `max_step` passes; `max_step + ε` is rejected.
#[test]
fn link_boundary_at_max_step() {
    let mut g = crate::SpanGrid::flat(0.0, 5.0, 0.0, 5.0, 1.0);
    let i = g.span_range(1, 0).start;
    g.spans[i].y = g.max_step;
    assert!(
        g.link_to(ground(&g, 0, 0), 1, 0).is_some(),
        "exact max_step"
    );
    g.spans[i].y += 0.001;
    assert!(
        g.link_to(ground(&g, 0, 0), 1, 0).is_none(),
        "above max_step"
    );
}

#[test]
fn isolated_goal_has_no_path() {
    let mut g = open(5.0);
    raise(&mut g, 3, 3, 5.0); // a pillar top
    let path = g.calculate_path(Vec3::ZERO, Vec3::new(3.0, 5.0, 3.0));
    assert_eq!(path.status, NavPathStatus::Partial);
    let end = *path.corners.last().expect("a partial path");
    assert!(
        end.y == 0.0 && end.distance(Vec3::new(3.0, 0.0, 3.0)) <= 0.75,
        "ends beside the pillar: {end}"
    );
}
