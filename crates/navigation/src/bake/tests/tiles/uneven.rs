//! A border running over a ramp and a landing still joins where both sides can step across.

use glam::{Quat, Vec3};

use super::baked;
use crate::test_support::{add_box, add_floor, add_rotated_box};
use crate::NavPathStatus;
use rusty_scene::Scene;

/// A ramp rising 3 m along +z (z = 4 to 10), then a landing, over the border at x = 32 m; a pillar
/// in tile 0 only splits its region at the crest, off the cut lattice.
fn ramp_and_landing() -> Scene {
    let mut scene = Scene::new();
    add_floor(&mut scene, 24.0, 40.0, 0.0, 4.0);
    let angle = (3.0f32 / 6.0).atan();
    add_rotated_box(
        &mut scene,
        Vec3::new(32.0, 1.5 - 0.05 / angle.cos(), 7.0),
        Vec3::new(16.0, 0.1, 6.0 / angle.cos()),
        Quat::from_rotation_x(-angle),
        true,
    );
    add_box(
        &mut scene,
        Vec3::new(24.0, 2.9, 10.0),
        Vec3::new(40.0, 3.0, 36.0),
    );
    add_box(
        &mut scene,
        Vec3::new(26.0, 3.0, 10.5),
        Vec3::new(31.0, 5.0, 12.0),
    );
    scene
}

#[test]
fn a_border_over_a_ramp_and_landing_joins_where_both_sides_can_step() {
    let g = baked(&ramp_and_landing());
    let tile = |p: Vec3| g.tile_of(g.world_to_grid(p).0, g.world_to_grid(p).1);
    for z in [2.0, 7.0, 9.5, 14.0, 30.0] {
        let y = (z - 4.0f32).clamp(0.0, 6.0) * 0.5;
        let (a, b) = (Vec3::new(28.0, y, z), Vec3::new(36.0, y, z));
        assert_ne!(tile(a), tile(b), "two tiles");
        let path = g.calculate_path(a, b);
        assert_eq!(
            path.status,
            NavPathStatus::Complete,
            "across the border at z = {z}"
        );
        let len = crate::path_length(&path.corners);
        assert!(
            len < 9.0,
            "across the border at z = {z} is straight: {len} m"
        );
    }
}
