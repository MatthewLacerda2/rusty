//! A panel is first probed at a few points, then taken for all lit or all hidden: a pane over
//! part of it is neither.

use glam::Vec3;

use super::pane_tests::{lamp, near, pane, scene, THROUGH};
use super::rays::Rays;
use super::rng::Rng;
use super::trace::Tracer;
use super::*;

fn direct(panes: Vec<BakeMesh>, probed: bool, seed: u64) -> Vec3 {
    let area = LightShape::Area(AreaShape {
        center: Vec3::Y * 4.0,
        right: Vec3::X * 2.0,
        up: Vec3::Z * 2.0,
        forward: Vec3::NEG_Y,
        range: 20.0,
    });
    let scene = scene(panes, vec![lamp(area)], 0.0);
    let rays = Rays::of(&scene);
    let tracer = Tracer::new(&scene, &rays);
    let tracer = if probed {
        tracer
    } else {
        tracer.without_probe()
    };
    let mut rng = Rng::new(seed, 0, 0);
    let texel = tracer.texel(Vec3::ZERO, Vec3::Y, (1, 1024), 1, &mut rng);
    texel.direct
}

/// Over what a texel at the origin sees of the panel past `from` along `x` (and `z`, `corner`).
fn over(from: f32, corner: bool, opacity: f32) -> BakeMesh {
    let mut m = pane(2.0, opacity, false);
    for p in &mut m.positions {
        p.x = p.x.max(from);
        p.z = if corner { p.z.max(from) } else { p.z };
    }
    m
}

#[test]
fn a_pane_over_an_area_light_tints_the_part_it_covers() {
    let clear = direct(Vec::new(), true, 1);
    let whole = direct(vec![pane(2.0, 0.4, false)], true, 1);
    near(whole, clear * THROUGH, "whole");
    let half = direct(vec![over(0.0, false, 0.4)], true, 1);
    near(half, clear * (THROUGH + 1.0) * 0.5, "half");
}

/// A sixteenth of the panel, which the probe always meets and its few checks mostly miss.
#[test]
fn a_pane_the_probe_met_is_not_taken_for_a_clear_view() {
    for seed in 0..8 {
        let part = || vec![over(0.25, true, 0.95)];
        near(
            direct(part(), true, seed),
            direct(part(), false, seed),
            "corner",
        );
    }
}
