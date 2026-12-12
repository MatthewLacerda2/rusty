use glam::Vec3;

use super::{baked, floored, joined};
use crate::test_support::add_box;

fn walls(gap: f32) -> rusty_scene::Scene {
    let mut scene = floored(16.0, 16.0);
    let (lo, hi) = (8.0 - gap / 2.0, 8.0 + gap / 2.0);
    add_box(
        &mut scene,
        Vec3::new(7.8, 0.0, -2.0),
        Vec3::new(8.2, 3.0, lo),
    );
    add_box(
        &mut scene,
        Vec3::new(7.8, 0.0, hi),
        Vec3::new(8.2, 3.0, 18.0),
    );
    scene
}

#[test]
fn a_doorway_narrower_than_the_agent_parts_the_rooms() {
    let g = baked(&walls(0.8));
    assert!(!joined(
        &g,
        Vec3::new(3.0, 0.0, 8.0),
        Vec3::new(13.0, 0.0, 8.0)
    ));
}

#[test]
fn a_doorway_wider_than_the_agent_joins_them() {
    let g = baked(&walls(2.5));
    assert!(joined(
        &g,
        Vec3::new(3.0, 0.0, 8.0),
        Vec3::new(13.0, 0.0, 8.0)
    ));
}
