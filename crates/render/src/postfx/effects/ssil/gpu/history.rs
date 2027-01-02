use crate::postfx::effects::ssil;
use crate::test_gpu::ssil::{draw, eye, on, patch, patch_at, renderer, scene, view, FLOOR, LAMP};
use rusty_components::Ssil;

/// A share of the lit bounce.
const GONE: f32 = 0.01;

const CRAWL: f32 = 0.1;

fn bounce(on_frame: &[u8], off_frame: &[u8]) -> f32 {
    patch(on_frame, FLOOR)[0] - patch(off_frame, FLOOR)[0]
}

#[test]
fn gpu_a_light_switched_off_is_gone_a_frame_after_its_last_bounce() {
    let Some(mut r) = renderer() else { return };
    for bounces in [1, 3, 5] {
        fades(&mut r, bounces);
    }
}

fn fades(r: &mut crate::Renderer, bounces: u32) {
    let ssil = Ssil { bounces, ..on(1.0) };
    let (mut lit, lamp) = scene(ssil, LAMP);
    let (mut v, cam) = (view(r), eye(0.0));
    let off_scene = |light| scene(Ssil::default(), light).0;
    let mut frame = Vec::new();
    for _ in 0..6 {
        frame = draw(r, &mut v, &lit, &cam);
    }
    let before = bounce(
        &frame,
        &crate::test_gpu::ssil::settled(r, &off_scene(LAMP), 1),
    );
    lit.world.light_mut(lamp).unwrap().intensity = 0.0;
    let frames = bounces + 1;
    for _ in 0..frames {
        frame = draw(r, &mut v, &lit, &cam);
    }
    let dark = crate::test_gpu::ssil::settled(r, &off_scene(0.0), 1);
    let after = bounce(&frame, &dark);
    eprintln!("[ssil] {bounces} bounces: {before} lit, {after} {frames} frames after");
    assert!(
        before > 0.0 && after <= before * GONE,
        "it fades, not sticks"
    );
}

#[test]
fn gpu_a_turning_camera_does_not_crawl() {
    let Some(mut r) = renderer() else { return };
    let (lit, dark) = (scene(on(1.0), LAMP).0, scene(Ssil::default(), LAMP).0);
    let (mut v, mut plain) = (view(&r), view(&r));
    let mut seen = Vec::new();
    for i in 0..24 {
        let yaw = i as f32 * 0.5;
        let cam = eye(yaw);
        let (on, off) = (
            draw(&mut r, &mut v, &lit, &cam),
            draw(&mut r, &mut plain, &dark, &cam),
        );
        if i >= 12 {
            seen.push(patch_at(&on, FLOOR, yaw)[0] - patch_at(&off, FLOOR, yaw)[0]);
        }
    }
    let mean = seen.iter().sum::<f32>() / seen.len() as f32;
    let step = seen
        .windows(2)
        .map(|w| (w[1] - w[0]).abs())
        .fold(0.0, f32::max);
    eprintln!("[ssil] the floor point's bounce while turning: {seen:?}");
    assert!(
        mean > 0.0 && step <= mean * CRAWL,
        "a frame-to-frame step of {step} on {mean}"
    );
}

#[test]
fn gpu_a_nan_in_last_frames_light_never_spreads() {
    let Some(mut r) = renderer() else { return };
    let (lit, _) = scene(on(1.0), LAMP);
    let (mut v, cam) = (view(&r), eye(0.0));
    for _ in 0..3 {
        draw(&mut r, &mut v, &lit, &cam);
    }
    ssil::poison_source(&v.post_fx, &r.queue);
    draw(&mut r, &mut v, &lit, &cam);
    let result = ssil::result_texels(&v.post_fx, &r.device, &r.queue);
    assert!(
        result.iter().all(|c| c.is_finite()),
        "the result stays finite"
    );
    assert!(
        result.iter().any(|c| c.max_element() > 0.0),
        "and still lit"
    );
}

#[test]
fn gpu_a_cut_starts_the_history_over() {
    let Some(mut r) = renderer() else { return };
    let (lit, _) = scene(on(1.0), LAMP);
    let (mut v, cam) = (view(&r), eye(0.0));
    for _ in 0..3 {
        draw(&mut r, &mut v, &lit, &cam);
    }
    let (other, _) = scene(on(1.0), LAMP);
    let first = draw(&mut r, &mut v, &other, &cam);
    let off = crate::test_gpu::ssil::settled(&mut r, &scene(Ssil::default(), LAMP).0, 1);
    assert!(
        first == off,
        "a cut adds nothing, rather than last scene's light"
    );
}
