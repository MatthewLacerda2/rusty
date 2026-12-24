use glam::Vec3;

use super::gpu_fixture::{meadow, red, shot};
use crate::motion::gpu_fixture::renderer;
use rusty_scene::Camera;

/// Looking along -z over a field that starts `away` metres off.
fn before_the_field(away: f32) -> Camera {
    Camera::new(Vec3::new(0.0, 1.7, 20.0 + away), -90.0, -4.0)
}

#[test]
fn gpu_the_clumps_drawn_fall_with_distance() {
    let Some(mut r) = renderer() else { return };
    let (mut scene, ground) = meadow(10.0);
    let mut grass = scene.world.grass_renderer_mut(ground).unwrap();
    grass.draw_distance = 60.0;
    drop(grass);
    let at = |away: f32| before_the_field(away);
    let counts =
        [0.0, 6.0, 12.0, 24.0, 40.0, 59.5].map(|d| shot(&mut r, &scene, &at(d)).1.grass_clumps);
    assert!(counts.windows(2).all(|w| w[0] > w[1]), "{counts:?}");
    assert!(counts[5] < 20, "nearly none by the end: {counts:?}");
    let grown = r.grass.grown;
    shot(&mut r, &scene, &at(6.0));
    assert_eq!(r.grass.grown, grown, "thinned from the same clumps");
}

#[test]
fn gpu_no_row_of_grass_pops_in_as_the_camera_nears() {
    let Some(mut r) = renderer() else { return };
    let (mut scene, ground) = meadow(10.0);
    let mut grass = scene.world.grass_renderer_mut(ground).unwrap();
    (grass.draw_distance, grass.size) = (24.0, 1.0);
    drop(grass);
    // Its first cells come into the draw distance, then a row of them each 8 m.
    let steps = (0..=60).map(|i| 24.5 - i as f32 * 0.25);
    let seen: Vec<usize> = steps
        .map(|away| red(&shot(&mut r, &scene, &before_the_field(away)).0))
        .collect();
    let most = *seen.iter().max().unwrap();
    assert!(seen[0] == 0 && most > 300, "{seen:?}");
    let jump = seen.windows(2).map(|w| w[1].abs_diff(w[0])).max();
    assert!(jump.unwrap() < most / 8, "a step of 0.25 m: {seen:?}");
}
