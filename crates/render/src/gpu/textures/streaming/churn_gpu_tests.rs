//! A budget below what a turning camera sees: a glance away and back reads nothing again.

use glam::Vec3;

use super::gpu_tests::{dropped, gradient, starve};
use super::sight::HOLD;
use crate::{RenderView, Renderer, OFFSCREEN_FORMAT};
use rusty_asset::MapRef;
use rusty_scene::{Camera, Scene};

const RES: u32 = 256;
const SIDE: u32 = 512;
/// Two close boxes ahead and two behind: each side fits in the 3 MB below, both do not.
const BUDGET_MB: u32 = 3;
const TURN: u32 = 6;

fn room(maps: &[MapRef]) -> Scene {
    let placed: Vec<_> = maps.iter().map(|m| (m, 1.5)).collect();
    let mut scene = super::gpu_tests::boxes(&placed);
    for i in 0..maps.len() {
        let id = scene.find_entity_by_name(&format!("Box_{i}")).unwrap();
        let side = if i % 2 == 0 { -0.6 } else { 0.6 };
        let z = if i < 2 { -1.5 } else { 1.5 };
        scene.world.transform_mut(id).unwrap().position = Vec3::new(side, 0.0, z);
    }
    scene
}

/// `frames` looking ahead or behind; the budget holds in each.
fn look(r: &mut Renderer, scene: &Scene, ahead: bool, frames: u32) {
    let mut view = RenderView::offscreen(&r.device, OFFSCREEN_FORMAT, RES, RES);
    let eye = Camera::new(Vec3::ZERO, if ahead { -90.0 } else { 90.0 }, 0.0);
    for _ in 0..frames {
        let out = view.color_target_view().unwrap();
        r.render(&mut view, scene, &eye, &out, false);
        std::thread::sleep(std::time::Duration::from_millis(3));
        let held = r.frame_counters.texture_bytes;
        let budget = u64::from(r.quality.texture_streaming.budget_mb) << 20;
        assert!(held <= budget, "{held} bytes held over {budget}");
    }
}

#[test]
fn gpu_a_camera_turning_to_and_fro_over_a_short_budget_stops_reading() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    r.stream_textures(true);
    let maps: Vec<_> = (0..4)
        .map(|i| gradient(&format!("churn_{i}"), SIDE))
        .collect();
    let scene = room(&maps);
    r.quality.texture_streaming.budget_mb = BUDGET_MB;
    starve(&mut r, &scene, RES, &[]);
    let to_and_fro = |r: &mut Renderer| {
        look(r, &scene, true, TURN);
        look(r, &scene, false, TURN);
        r.stream_counts()
    };
    let mut last = to_and_fro(&mut r);
    let settled = (0..30).any(|_| {
        let now = to_and_fro(&mut r);
        r.streaming.pending() == 0 && std::mem::replace(&mut last, now) == now
    });
    assert!(settled, "each turn reads again: {last:?}");
    assert!(last.reads >= 4, "each side grew: {last:?}");
    for _ in 0..10 {
        assert_eq!(to_and_fro(&mut r), last, "a turn read or shrank one again");
    }

    let need = |r: &Renderer| [0, 1].map(|i| dropped(r, &maps[i]));
    assert_ne!(need(&r), [0, 0], "short while both sides are looked at");
    let kept = (0..60).any(|_| {
        look(&mut r, &scene, true, HOLD as u32 / 20);
        need(&r) == [0, 0]
    });
    assert!(kept, "in view, each reaches its level: {:?}", need(&r));
}
