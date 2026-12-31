//! A re-size bakes the light's statics again, so sizes hold while the view comes and goes.
use std::collections::BTreeMap;
use std::f32::consts::TAU;

use glam::Vec3;

use super::budget_tests::hall;
use super::cache::StaticTiles;
use super::persist_tests::{light, step};
use super::plan::{AtlasPlan, MAX_TILE};
use super::slots::{tests::lcg, ShadowSlots, KEEP_FRAMES};
use super::view::{Frame, Reach};
use crate::clusters::LocalLight;
use rusty_scene::{Camera, LightType, Scene};

/// Longer than a wanted size takes to settle.
const HALF_SWING: usize = 40;

fn size_of(plan: &AtlasPlan, light: usize) -> u32 {
    let shadow = plan.shadows.iter().find(|s| s.0 == light);
    plan.tiles[shadow.expect("shadowed").1 as usize].size
}

/// Tiles baked again after the first frame, as the camera swings from `near`: `far` gives the
/// lights still in view and the eye at the swing's other end.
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
fn room_an_evicted_light_leaves_goes_to_a_squeezed_one_only_once_it_lasts() {
    let crowd = [point(0.0, 1.0), point(1.0, 2.0), point(-1.0, 3.0)];
    let mut slots = ShadowSlots::default();
    let squeezed = step(&mut slots, &crowd, &[1, 2, 3], Vec3::ZERO);
    assert_eq!(size_of(&squeezed, 0), MAX_TILE / 2);

    let spot = |x| light(LightType::Spotlight, Vec3::new(x, 0.0, -2.0), 4.0);
    let after = [crowd[0], spot(0.0), spot(0.5), spot(-0.5)];
    let mut sizes = || {
        let plan = step(&mut slots, &after, &[1, 4, 5, 6], Vec3::ZERO);
        [0, 1, 2, 3].map(|i| size_of(&plan, i))
    };
    for frame in 0..KEEP_FRAMES {
        let expected = [MAX_TILE / 2, MAX_TILE, MAX_TILE, MAX_TILE];
        assert_eq!(sizes(), expected, "frame {frame}");
    }
    assert_eq!(sizes(), [MAX_TILE; 4]);
}

/// Twenty lamps on a grid, each off its point by up to a metre.
fn lamp_grid(seed: u64) -> Vec<(LocalLight, bool)> {
    let mut state = seed;
    let mut random = || lcg(&mut state) as f32 / (1u32 << 31) as f32;
    let mut lamp = |i: usize| {
        let on_grid = Vec3::new((i % 5) as f32 - 2.0, 0.0, (i / 5) as f32 - 1.5) * 3.5;
        let off = Vec3::new(random() - 0.5, random() - 0.5, random() - 0.5) * 2.0;
        light(LightType::Point, on_grid + off, 0.5 + random())
    };
    (0..20).map(|i| (lamp(i), true)).collect()
}

/// Unlike the turns above, lights enter as others leave.
#[test]
fn a_camera_swinging_through_a_grid_of_lamps_resizes_none_that_stays_in_view() {
    const SWING: usize = 240;
    let ids: Vec<u32> = (0..20).collect();
    for seed in 0..40 {
        let lights = lamp_grid(seed);
        let mut slots = ShadowSlots::default();
        let mut before = BTreeMap::new();
        for frame in 0..8 * SWING {
            let turn = (frame as f32 / SWING as f32 * TAU).sin() * 1.5;
            let yaw = turn.to_degrees() - 90.0;
            let view = Frame {
                lights: &lights,
                ids: &ids,
                view_proj: Camera::new(Vec3::ZERO, yaw, 0.0).build_view_projection(16.0 / 9.0),
                eye: Vec3::ZERO,
                size: super::AtlasSize::UNSAID,
                reach: Reach::ENDLESS,
            };
            let plan = slots.plan(None, &view, |_| true);
            let sizes = (plan.shadows.iter()).map(|&(i, t)| (i, plan.tiles[t as usize].size));
            let sizes: BTreeMap<usize, u32> = sizes.collect();
            for (light, size) in &sizes {
                let was = before.get(light).unwrap_or(size);
                // Its first swings may squeeze it, never let it back.
                let steady = size == was || frame < 2 * SWING && size < was;
                assert!(
                    steady,
                    "layout {seed}, frame {frame}: {light} {was} -> {size}"
                );
            }
            before = sizes;
        }
    }
}
