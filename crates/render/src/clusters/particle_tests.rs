//! Where a budget is short, the scene's lights outrank particle lights.

use glam::Vec3;

use super::bin::{bin_ranked, Binned};
use super::grid::AabbCache;
use super::*;
use rusty_scene::Camera;

fn grid() -> ClusterGrid {
    ClusterGrid::new(&Camera::new(Vec3::ZERO, -90.0, 0.0), 16.0 / 9.0)
}

fn light(x: f32, z: f32, intensity: f32) -> LocalLight {
    LocalLight::point(Vec3::new(x, 0.0, z), [1.0; 3], intensity, 1.0)
}

fn listed(binned: &Binned) -> Vec<u32> {
    let mut all = binned.indices.clone();
    all.sort_unstable();
    all.dedup();
    all
}

fn ranked(lights: &[LocalLight], scene: usize) -> Binned {
    bin_ranked(&grid(), lights, scene, &mut AabbCache::default())
}

/// `MAX_VISIBLE_LIGHTS - 1` dim scene lights far off, then bright near particle lights.
fn crowd() -> Vec<LocalLight> {
    let spread = |i: usize| ((i % 9) as f32 - 4.0) * 3.0;
    let mut lights: Vec<_> = (0..MAX_VISIBLE_LIGHTS - 1)
        .map(|i| light(spread(i), -30.0 - 3.0 * (i / 9) as f32, 0.1))
        .collect();
    lights.extend([
        light(0.0, -4.0, 50.0),
        light(0.5, -4.0, 9.0),
        light(0.5, -20.0, 9.0),
    ]);
    lights
}

#[test]
fn past_the_camera_budget_particle_lights_drop_first_dimmest_and_farthest_first() {
    let lights = crowd();
    let scene = MAX_VISIBLE_LIGHTS - 1;
    let binned = ranked(&lights, scene);
    assert_eq!(binned.dropped, 2);
    let want: Vec<u32> = (0..=scene as u32).collect();
    assert_eq!(listed(&binned), want, "every scene light and the brightest");

    // The same lights bin the same, and losing a dropped one changes nothing that is kept.
    assert_eq!(ranked(&lights, scene).indices, binned.indices);
    let mut fewer = lights.clone();
    fewer.pop();
    assert_eq!(ranked(&fewer, scene).indices, binned.indices);

    // Unranked, the far dim scene lights would have been the ones to go.
    assert!(listed(&ranked(&lights, lights.len())).contains(&(scene as u32 + 2)));
}

#[test]
fn a_full_cluster_keeps_the_scenes_lights_over_brighter_particle_lights() {
    let mut lights = vec![light(0.0, -6.0, 0.1); 2];
    lights.extend(vec![light(0.0, -6.0, 40.0); MAX_CLUSTER_LIGHTS]);
    let binned = ranked(&lights, 2);
    assert!(binned.cluster_dropped > 0);
    for &[offset, count] in binned.ranges.iter().filter(|r| r[1] > 0) {
        let list = &binned.indices[offset as usize..(offset + count) as usize];
        assert!(list.starts_with(&[0, 1]), "{list:?}");
    }
}
