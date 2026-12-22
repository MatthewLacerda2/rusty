//! What each change does to an update held across frames.

use glam::Vec3;

use super::mode_tests::{frame, realtime, shown};
use super::room_tests::RES;
use crate::Renderer;
use rusty_scene::{RefreshMode, Scene, TimeSlicing};

/// An `IndividualFaces` probe (14 frames) asked once, five frames in: its id.
fn under_way(r: &mut Renderer) -> (Scene, u32) {
    let mut scene = realtime(RefreshMode::ViaScripting);
    scene
        .reflection_probes
        .edit(0, |p| p.time_slicing = TimeSlicing::IndividualFaces);
    let id = scene.reflection_probes.request_render(0).unwrap();
    (0..5).for_each(|_| frame(r, &scene));
    (scene, id)
}

/// Frames until `id` finishes.
fn finishes_in(r: &mut Renderer, scene: &Scene, id: u32) -> usize {
    (1..60)
        .find(|_| {
            frame(r, scene);
            scene.reflection_probes.renders.is_finished(id)
        })
        .expect("it finishes")
}

/// The frames left after `change`: 9 where the update goes on, 14 where it starts over.
fn after(change: impl FnOnce(&mut Scene)) -> Option<usize> {
    let mut r = crate::test_gpu::headless_or_skip(RES, RES)?;
    let (mut scene, id) = under_way(&mut r);
    change(&mut scene);
    Some(finishes_in(&mut r, &scene, id))
}

#[test]
fn gpu_a_moved_probe_finishes_the_update_under_way() {
    let moved = |s: &mut Scene| s.reflection_probes.move_probe(0, Vec3::X);
    assert!(after(moved).is_none_or(|n| n == 9));
}

#[test]
fn gpu_another_probe_added_leaves_the_update_under_way() {
    let added = |s: &mut Scene| {
        s.reflection_probes.add(Vec3::splat(40.0), Vec3::ONE);
    };
    assert!(after(added).is_none_or(|n| n == 9));
}

#[test]
fn gpu_a_resolution_change_play_and_a_load_start_the_update_over() {
    let resized = |s: &mut Scene| {
        s.reflection_probes
            .edit(0, |p| p.resolution = Some(RES * 2));
    };
    assert!(after(resized).is_none_or(|n| n == 14), "resolution");
    assert!(
        after(|s| s.set_playing(true)).is_none_or(|n| n == 14),
        "Play"
    );
    assert!(after(Scene::renew_id).is_none_or(|n| n == 14), "a load");
}

#[test]
fn gpu_a_render_asked_during_an_update_waits_for_the_next() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let (scene, first) = under_way(&mut r);
    let late = scene.reflection_probes.request_render(0).unwrap();
    assert_eq!(finishes_in(&mut r, &scene, first), 9);
    assert!(!scene.reflection_probes.renders.is_finished(late));
    assert_eq!(finishes_in(&mut r, &scene, late), 14);
}

#[test]
fn gpu_an_every_frame_probe_that_always_moves_still_updates() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let mut scene = realtime(RefreshMode::EveryFrame);
    scene
        .reflection_probes
        .edit(0, |p| p.time_slicing = TimeSlicing::AllFacesAtOnce);
    for n in 1..=9 {
        let x = n as f32 * 0.01;
        scene.reflection_probes.move_probe(0, Vec3::X * x);
        frame(&mut r, &scene);
        assert_eq!(shown(&r, 0).is_some(), n == 9, "frame {n}");
    }
}
