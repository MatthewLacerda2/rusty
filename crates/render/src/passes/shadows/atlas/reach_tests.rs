use glam::Vec3;

use super::budget_tests::hall;
use super::fit::AtlasSize;
use super::persist_tests::{light, SIDE};
use super::plan::{AtlasPlan, MAX_TILE};
use super::slots::ShadowSlots;
use super::static_tests::{bake, frame, lamp_room, RES};
use super::view::{Frame, Reach};
use super::MAX_TILES;
use crate::clusters::{LocalLight, MAX_VISIBLE_LIGHTS};
use crate::ibl::cubemap_capture::{CaptureLens, CaptureSky};
use crate::ibl::faces::CubemapFace;
use crate::{RenderView, OFFSCREEN_FORMAT};
use rusty_scene::{Camera, LightType};

fn step(slots: &mut ShadowSlots, lights: &[LocalLight], z: f32, atlas: (u32, Reach)) -> AtlasPlan {
    let requests: Vec<_> = lights.iter().map(|&l| (l, true)).collect();
    let ids: Vec<u32> = (0..lights.len() as u32).collect();
    let eye = Vec3::new(0.0, 0.0, z);
    let (side, reach) = atlas;
    let frame = Frame {
        lights: &requests,
        ids: &ids,
        view_proj: Camera::new(eye, -90.0, 0.0).build_view_projection(16.0 / 9.0),
        eye,
        size: AtlasSize::of_side(side),
        reach,
    };
    slots.plan(None, &frame, |_| true)
}

fn lamp() -> [LocalLight; 1] {
    [light(LightType::Point, Vec3::ZERO, 1.0)]
}

#[test]
fn a_lamp_past_the_distance_draws_nothing_and_soon_holds_no_tile() {
    let mut slots = ShadowSlots::default();
    let atlas = (SIDE, Reach::of(30.0));
    let mut at = |z| {
        let plan = step(&mut slots, &lamp(), z, atlas);
        assert_eq!(plan.dropped, 0, "too far is not dropped for want of room");
        (plan.tiles.len(), slots.held_cells().0)
    };
    assert_eq!(at(29.9), (6, 6));
    assert_eq!(at(30.0), (0, 6), "at the distance, where the fade ends");
    assert_eq!(at(32.9), (0, 6), "kept for a camera that turns back");
    assert_eq!(at(33.1), (0, 0), "given back");
    assert_eq!(at(29.9), (6, 6));
}

#[test]
fn gpu_a_live_probe_far_from_a_lamp_takes_no_tile_from_the_player() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let mut view = RenderView::offscreen(&r.device, OFFSCREEN_FORMAT, RES, RES);
    let scene = lamp_room();
    let before = frame(&mut r, &mut view, &scene);
    let held = r.shadow_renderer.atlas.slots.held_cells();
    assert_ne!(held.0, 0);
    let mut face = RenderView::targetless(&r.device, OFFSCREEN_FORMAT, RES, RES);
    let at = (Vec3::X * 200.0, CaptureSky::Live(CaptureLens::default()));
    r.capture_faces(&mut face, &scene, at, &CubemapFace::ALL, |_, _, _, c| {
        c.send();
    });
    assert_eq!(r.shadow_renderer.atlas.slots.held_cells(), held);
    assert!(before == frame(&mut r, &mut view, &scene));
    assert_eq!(bake(&r), (7, 0), "nothing baked again");
}

#[test]
fn crossing_the_distance_back_and_forth_moves_no_tile() {
    let near = light(LightType::Point, Vec3::new(1.0, 0.0, 22.0), 1.0);
    let lights = [near, lamp()[0]];
    let mut slots = ShadowSlots::default();
    let atlas = (SIDE, Reach::of(30.0));
    let first = step(&mut slots, &lights, 29.0, atlas).tiles;
    assert_eq!(first.len(), 12);
    let held = slots.held_cells().0;
    for frame in 0..100 {
        let out = frame % 2 == 0;
        let plan = step(&mut slots, &lights, if out { 31.0 } else { 29.0 }, atlas);
        let want = if out { &first[..6] } else { &first[..] };
        assert_eq!(plan.tiles, want, "frame {frame}");
        assert_eq!(slots.held_cells().0, held, "none is freed, frame {frame}");
    }
}

#[test]
fn a_larger_atlas_gives_more_lamps_a_sharp_tile_and_none_spills() {
    let sharp = |side| {
        let mut slots = ShadowSlots::default();
        // Another size's tiles are nobody's.
        step(&mut slots, &hall(), 0.0, (SIDE, Reach::ENDLESS));
        let plan = step(&mut slots, &hall(), 0.0, (side, Reach::ENDLESS));
        let fits = |t: &super::Tile| t.origin.iter().all(|&at| at + t.size <= side);
        assert!(plan.tiles.iter().all(fits), "{side}");
        assert!(plan.texels() <= u64::from(side).pow(2));
        plan.tiles.iter().filter(|t| t.size == MAX_TILE).count()
    };
    let counts = [512, 1024, 2048, 4096].map(sharp);
    assert!(counts.is_sorted() && counts[3] > counts[2], "{counts:?}");
}

#[test]
fn a_view_full_of_point_lights_fits_the_tile_buffers() {
    let lights: Vec<_> = (0..MAX_VISIBLE_LIGHTS)
        .map(|i| light(LightType::Point, Vec3::new(i as f32 * 0.01, 0.0, 0.0), 1.0))
        .collect();
    let plan = step(
        &mut ShadowSlots::default(),
        &lights,
        6.0,
        (8192, Reach::ENDLESS),
    );
    assert_eq!((plan.dropped, plan.tiles.len()), (0, MAX_TILES));
}
