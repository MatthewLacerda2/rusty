//! A level changed while it lights the view.

use super::super::rings::{down, on_wall, street, taken, wide, LONG};
use super::*;
use crate::postfx::effects::surface_cache::level::HANDOVER;
use rusty_core::settings::quality::EffectQuality;

fn cache(view: &RenderView) -> &SurfaceCache {
    view.post_fx.targets.get::<SurfaceCache>().expect("runs")
}

/// Each frame's light on the wall `z` along, and its share.
fn watched(
    r: &mut Renderer,
    view: &mut RenderView,
    (scene, cam, p): (&Scene, &Camera, Vec3),
    n: u32,
) -> Vec<(f32, f32)> {
    let mut look = |_| {
        frames(r, view, scene, cam, 1);
        let (light, share) = taken(r, view, cam, p);
        (light.x, share)
    };
    (0..n).map(&mut look).collect()
}

fn goes_on(what: &str, was: f32, run: &[(f32, f32)]) {
    let share = run.iter().map(|l| l.1).fold(1.0, f32::min);
    let off = (run.iter().map(|l| (l.0 / was - 1.0).abs())).fold(0.0, f32::max);
    eprintln!("[surface cache] {what}: {off} off {was} at most, share {share}");
    assert!(share > 0.95 && off < 0.12, "{what}: {off} off, {share}");
}

#[test]
fn gpu_a_level_changed_in_play_keeps_the_light_on_and_lets_the_old_buffers_go() {
    let Some(mut r) = renderer() else {
        return;
    };
    let mut scene = street();
    let (cam, p) = (down(0.0), on_wall(-10.0));
    let mut view = wide(&r);
    frames(&mut r, &mut view, &scene, &cam, LONG);
    let was = taken(&r, &view, &cam, p).0.x;
    let mut held = r.frame_counters.surface_cache_bytes;
    let [low, medium, high] = LEVELS;
    for to in [low, high, medium] {
        level(&mut scene, to);
        let run = watched(&mut r, &mut view, (&scene, &cam, p), 1);
        let both = r.frame_counters.surface_cache_bytes;
        assert!(both > held, "{to:?}: the new fills beside the old");
        let rest = watched(&mut r, &mut view, (&scene, &cam, p), HANDOVER + 30);
        goes_on(&format!("{to:?}"), was, &[run, rest].concat());
        held = r.frame_counters.surface_cache_bytes;
        assert!(held < both && cache(&view).next.is_none(), "{to:?}");
    }
}

#[test]
fn gpu_a_change_of_rays_or_resolution_keeps_every_patch() {
    let Some(mut r) = renderer() else {
        return;
    };
    let mut scene = street();
    let (cam, p) = (down(0.0), on_wall(-10.0));
    volume(&mut scene, |s| s.quality = EffectQuality::Custom);
    let mut view = wide(&r);
    frames(&mut r, &mut view, &scene, &cam, LONG);
    let was = taken(&r, &view, &cam, p).0.x;
    let patches = cache(&view).patches.clone();
    for (rays, divisor) in [(8, 2), (4, 4), (4, 1), (1, 3)] {
        volume(&mut scene, |s| {
            (s.rays, s.resolution_divisor) = (rays, divisor);
        });
        let run = watched(&mut r, &mut view, (&scene, &cam, p), 10);
        goes_on(&format!("{rays} rays, a {divisor}th"), was, &run);
        assert!(cache(&view).patches == patches, "remade");
        assert!(cache(&view).next.is_none());
    }
}

/// The one that fills moves with the World, and a new scene leaves neither.
#[test]
fn gpu_an_origin_shift_a_change_back_and_a_stop_while_another_level_fills() {
    let Some(mut r) = renderer() else {
        return;
    };
    let mut scene = street();
    let (mut cam, mut p) = (down(0.0), on_wall(-10.0));
    let mut view = wide(&r);
    frames(&mut r, &mut view, &scene, &cam, LONG);
    let was = taken(&r, &view, &cam, p).0.x;
    level(&mut scene, EffectQuality::Low);
    watched(&mut r, &mut view, (&scene, &cam, p), HANDOVER - 6);
    let by = scene.shift_origin(glam::IVec3::new(3, 0, -5));
    (cam.position, p) = (cam.position + by, p + by);
    let run = watched(&mut r, &mut view, (&scene, &cam, p), 20);
    assert!(cache(&view).next.is_none(), "taken over");
    goes_on("shifted on the way", was, &run);

    let patches = cache(&view).patches.clone();
    level(&mut scene, EffectQuality::High);
    watched(&mut r, &mut view, (&scene, &cam, p), 5);
    level(&mut scene, EffectQuality::Low);
    let run = watched(&mut r, &mut view, (&scene, &cam, p), 5);
    goes_on("changed back", was, &run);
    assert!(cache(&view).patches == patches && cache(&view).next.is_none());

    level(&mut scene, EffectQuality::High);
    watched(&mut r, &mut view, (&scene, &cam, p), 5);
    scene.set_playing(true);
    frames(&mut r, &mut view, &scene, &cam, 1);
    let cache = cache(&view);
    assert!(cache.frame == 1 && cache.next.is_none() && cache.grid.rings == 5);
}
