//! A re-size bakes the light's statics again, so sizes hold while the view comes and goes.

use glam::Vec3;

use super::budget_tests::hall;
use super::cache::StaticTiles;
use super::persist_tests::{light, step};
use super::plan::{AtlasPlan, MAX_TILE};
use super::slots::{ShadowSlots, KEEP_FRAMES};
use crate::clusters::LocalLight;
use rusty_scene::{LightType, Scene};

/// Longer than a wanted size takes to settle.
const HALF_SWING: usize = 40;

fn size_of(plan: &AtlasPlan, light: usize) -> u32 {
    let shadow = plan.shadows.iter().find(|s| s.0 == light);
    plan.tiles[shadow.expect("shadowed").1 as usize].size
}

/// Tiles baked again after the first frame, as the camera swings from
/// `near`: `far` gives the lights still in
/// view and the eye at the swing's other end.
fn rebakes(lights: &[LocalLight], [start, near]: [Vec3; 2], far: (usize, Vec3)) -> usize {
    let scene = (Scene::new().id(), 0, 0);
    let ids: Vec<u32> = (0..lights.len() as u32).collect();
    let (mut slots, mut cache) = (ShadowSlots::default(), StaticTiles::default());
    let first = step(&mut slots, lights, &ids, start);
    cache.commit(scene, first.tiles);
    let mut total = 0;
    for frame in 0..20 * HALF_SWING {
        let (gone, eye) = [(0, near), far][frame / HALF_SWING % 2];
        let plan = step(&mut slots, &lights[gone..], &ids[gone..], eye);
        assert_eq!(plan.dropped, 0, "frame {frame}");
        let stale = cache.stale(scene, &plan.tiles);
        total += stale.len();
        cache.commit(scene, stale.iter().map(|&i| plan.tiles[i]));
    }
    total
}

fn point(x: f32, intensity: f32) -> LocalLight {
    light(LightType::Point, Vec3::new(x, 0.0, -2.0), intensity)
}

#[test]
fn a_camera_that_turns_away_and_back_rebakes_nothing() {
    assert_eq!(rebakes(&hall(), [Vec3::ZERO; 2], (16, Vec3::ZERO)), 0);
}

#[test]
fn a_camera_that_sways_past_a_size_step_rebakes_nothing() {
    let far = Vec3::new(0.0, 0.0, 2.6);
    assert_eq!(rebakes(&hall(), [Vec3::ZERO; 2], (0, far)), 0);
}

#[test]
fn lights_that_swap_importance_keep_their_sizes() {
    let three = [point(-1.0, 1.0), point(0.0, 1.0), point(1.0, 1.0)];
    let swing = |x: f32| Vec3::new(x, 0.0, 1.9);
    assert_eq!(
        rebakes(&three, [Vec3::ZERO, swing(-1.0)], (0, swing(1.0))),
        0
    );
}

#[test]
fn a_light_that_enters_changes_another_ones_size_once() {
    let lights = [point(0.0, 1.0), point(1.0, 2.0), point(-1.0, 3.0)];
    let mut slots = ShadowSlots::default();
    let two = step(&mut slots, &lights[..2], &[1, 2], Vec3::ZERO);
    assert_eq!([0, 1].map(|i| size_of(&two, i)), [MAX_TILE; 2]);
    for frame in 0..KEEP_FRAMES {
        let plan = step(&mut slots, &lights, &[1, 2, 3], Vec3::ZERO);
        let sizes = [0, 1, 2].map(|i| size_of(&plan, i));
        let expected = [MAX_TILE / 2, MAX_TILE, MAX_TILE];
        assert_eq!(sizes, expected, "frame {frame}");
    }
}

#[test]
fn room_an_evicted_light_leaves_is_handed_out_the_same_frame() {
    let crowd = [point(0.0, 1.0), point(1.0, 2.0), point(-1.0, 3.0)];
    let mut slots = ShadowSlots::default();
    let squeezed = step(&mut slots, &crowd, &[1, 2, 3], Vec3::ZERO);
    assert_eq!(size_of(&squeezed, 0), MAX_TILE / 2);

    let spot = |x| light(LightType::Spotlight, Vec3::new(x, 0.0, -2.0), 4.0);
    let after = [crowd[0], spot(0.0), spot(0.5), spot(-0.5)];
    let first = step(&mut slots, &after, &[1, 4, 5, 6], Vec3::ZERO);
    assert_eq!([0, 1, 2, 3].map(|i| size_of(&first, i)), [MAX_TILE; 4]);
    let second = step(&mut slots, &after, &[1, 4, 5, 6], Vec3::ZERO);
    assert_eq!(second.tiles, first.tiles);
}
