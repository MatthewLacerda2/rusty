//! The kept list against one made again every frame, over a walk past more than the budget holds.

use glam::Vec3;

use super::gpu_tests::{boxes, draw, dropped, gradient, settle};
use super::StreamCounts;
use crate::{RenderView, OFFSCREEN_FORMAT};
use rusty_asset::MapRef;
use rusty_scene::Camera;

const RES: u32 = 128;
const FRAMES: u32 = 150;

/// Each frame's levels, stream counts and picture.
type Walk = Vec<(Vec<u32>, StreamCounts, Vec<u8>)>;

fn walk(maps: &[MapRef], budget_mb: u32, kept: bool) -> Option<Walk> {
    let mut r = crate::test_gpu::headless_or_skip(RES, RES)?;
    r.stream_textures(true);
    r.stream_in_line();
    let placed: Vec<_> = (maps.iter().zip(1..))
        .map(|(m, i)| (m, 3.0 * i as f32))
        .collect();
    let scene = boxes(&placed);
    let mut view = RenderView::offscreen(&r.device, OFFSCREEN_FORMAT, RES, RES);
    let mut frames = Vec::new();
    for at in 0..FRAMES {
        // Ahead, a stop, a turn away and back.
        let ahead = at.min(60) as f32 * 0.2;
        let yaw = if (90..120).contains(&at) { 90.0 } else { -90.0 };
        let eye = Camera::new(Vec3::new(0.0, 0.0, -ahead), yaw, 0.0);
        r.quality.texture_streaming.budget_mb = if at < 5 { 0 } else { budget_mb };
        if !kept {
            r.streaming.list = Default::default();
            r.streaming.noted = Default::default();
            r.streaming.map_bytes = None;
        }
        let out = view.color_target_view().unwrap();
        r.render(&mut view, &scene, &eye, &out, false);
        let target = view.color_target().unwrap();
        let picture = crate::readback::read_texture_rgba8(&r.device, &r.queue, target, RES, RES);
        let levels = maps.iter().map(|m| dropped(&r, m)).collect();
        frames.push((levels, r.stream_counts(), picture));
    }
    Some(frames)
}

#[test]
fn gpu_a_walk_streams_and_draws_what_a_list_made_every_frame_does() {
    let maps: Vec<_> = (0..5)
        .map(|i| gradient(&format!("walk_{i}"), 512))
        .collect();
    for budget_mb in [2, 64] {
        let Some(kept) = walk(&maps, budget_mb, true) else {
            return;
        };
        let whole = walk(&maps, budget_mb, false).expect("an adapter");
        for (at, (kept, whole)) in kept.iter().zip(&whole).enumerate() {
            assert_eq!((&kept.0, kept.1), (&whole.0, whole.1), "frame {at}");
            assert!(kept.2 == whole.2, "frame {at}, {budget_mb} MB: the picture");
        }
        let (last, counts, _) = kept.last().unwrap();
        assert!(counts.shrinks > 0 && counts.reads > 0, "{counts:?}");
        eprintln!("[stream] {budget_mb} MB: {last:?} {counts:?}");
    }
}

#[test]
fn gpu_a_read_asked_over_a_still_scene_holds_its_room_from_the_next_frame() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    r.stream_textures(true);
    let map = gradient("walk_coming", 64);
    let scene = boxes(&[(&map, 2.0)]);
    settle(&mut r, &scene, RES, &[&map]);
    let held = r.hold_reads();
    r.stream_down(&map, 2);
    draw(&mut r, &scene, RES);
    let (_, _, skip) = held.try_recv().expect("its levels asked for");
    draw(&mut r, &scene, RES);
    assert_eq!(r.streaming.list.candidates[0].coming, Some(skip));
    assert!(held.try_recv().is_err(), "asked once");
}
