//! A frame with nothing casting per frame gathers no caster, and every change still draws on
//! the frame it happens.

use glam::Vec3;

use super::static_tests::{bake, block, frame, lamp_room, RES};
use crate::{RenderView, Renderer, OFFSCREEN_FORMAT};
use rusty_components::ShadowCasting;
use rusty_scene::Scene;

fn rig() -> Option<(Renderer, RenderView)> {
    let mut r = crate::test_gpu::headless_or_skip(RES, RES)?;
    r.time_stages(true);
    let view = RenderView::offscreen(&r.device, OFFSCREEN_FORMAT, RES, RES);
    Some((r, view))
}

fn gathered(r: &Renderer) -> bool {
    r.frame_stages().iter().any(|s| s.0 == "shadow_gather")
}

fn crate_at(scene: &mut Scene, is_static: bool) -> u32 {
    let at = Vec3::new(-1.0, 1.0, 0.0);
    block(scene, at, Vec3::splat(0.4), is_static)
}

fn cast(scene: &mut Scene, id: u32, mode: ShadowCasting) {
    scene.world.mesh_mut(id).unwrap().cast_shadows = mode;
}

#[test]
fn gpu_a_caster_that_starts_to_move_is_drawn_that_frame() {
    let Some((mut r, mut view)) = rig() else {
        return;
    };
    let mut scene = lamp_room();
    let id = crate_at(&mut scene, false);
    cast(&mut scene, id, ShadowCasting::Off);
    frame(&mut r, &mut view, &scene);
    let still = frame(&mut r, &mut view, &scene);
    assert!(!gathered(&r), "cached, and nothing casts per frame");
    assert_eq!((bake(&r), r.frame_counters.shadow_draws), ((7, 0), 0));

    cast(&mut scene, id, ShadowCasting::On);
    let moving = frame(&mut r, &mut view, &scene);
    assert!(gathered(&r) && moving != still);

    cast(&mut scene, id, ShadowCasting::Off);
    let left = frame(&mut r, &mut view, &scene);
    assert!(left == still, "its tiles take their bake back");
    frame(&mut r, &mut view, &scene);
    assert!(!gathered(&r), "and are left alone again");
}

/// Culling small keeps a static out of the bake.
#[test]
fn gpu_a_static_that_casts_each_frame_is_still_gathered() {
    let Some((mut r, mut view)) = rig() else {
        return;
    };
    let bare = frame(&mut r, &mut view, &lamp_room());
    let mut scene = lamp_room();
    let id = crate_at(&mut scene, true);
    scene.world.mesh_mut(id).unwrap().min_screen_size = 0.001;
    for n in 0..2 {
        let with = frame(&mut r, &mut view, &scene);
        assert!(gathered(&r) && with != bare, "frame {n}");
    }
}

#[test]
fn gpu_a_light_that_moves_redraws_its_tiles_that_frame() {
    let Some((mut r, mut view)) = rig() else {
        return;
    };
    let mut scene = lamp_room();
    frame(&mut r, &mut view, &scene);
    let still = frame(&mut r, &mut view, &scene);
    let lamps = scene.world.ids_with_light();
    scene.world.transform_mut(lamps[0]).unwrap().position += Vec3::Z * 0.5;
    let moved = frame(&mut r, &mut view, &scene);
    assert!(bake(&r).1 > 0 && moved != still);
}

#[test]
fn gpu_a_tile_that_lost_its_bake_is_copied_again_that_frame() {
    let Some((mut r, mut view)) = rig() else {
        return;
    };
    let mut scene = lamp_room();
    let id = crate_at(&mut scene, true);
    frame(&mut r, &mut view, &scene);
    let still = frame(&mut r, &mut view, &scene);
    cast(&mut scene, id, ShadowCasting::Off);
    let rebaked = frame(&mut r, &mut view, &scene);
    assert_eq!(
        bake(&r),
        (0, 7),
        "a static's cast mode is part of every bake"
    );
    assert!(rebaked != still, "copied into the active atlas");
}
