use crate::postfx::effects::taa;
use glam::IVec3;

use super::super::fixture::{eye, frame, renderer};
use super::line::{furthest, lined, raise, step, steps, view_at, wall, GLOW};
use crate::motion::gpu_fixture::{H, W};
use crate::postfx::effects::taa::params::Rules;
use crate::{RenderView, Renderer};
use rusty_core::settings::render_scale::RenderScale;
use rusty_scene::Scene;

const SETTLE: u32 = 24;
const AFTER: u32 = 4;

/// A view that held the line's locks before `cut` draws as a new view does, frame by frame.
fn starts_over(r: &mut Renderer, what: &str, cut: &dyn Fn(&Renderer, &mut RenderView, &mut Scene)) {
    let rules = Rules::default();
    let (mut v, mut s) = (view_at(r, 0.5), lined(1.0));
    steps(r, &mut v, (&s, rules), SETTLE);
    cut(r, &mut v, &mut s);
    let mut new = view_at(r, v.render_scale().get());
    for f in 1..=AFTER {
        let (a, b) = (step(r, &mut v, &s, rules), step(r, &mut new, &s, rules));
        assert!(a == b, "{what}, frame {f}: a lock outlived it");
    }
}

#[test]
fn gpu_no_lock_outlives_a_scene_load() {
    let Some(mut r) = renderer() else { return };
    starts_over(&mut r, "a scene load", &|_, _, s| *s = wall());
}

#[test]
fn gpu_no_lock_outlives_a_render_scale_change() {
    let Some(mut r) = renderer() else { return };
    starts_over(&mut r, "a render scale", &|r, v, s| {
        raise(s, 900.0);
        v.set_render_scale(RenderScale::new(0.67));
        v.resize(&r.device, W, H);
    });
}

#[test]
fn gpu_play_is_a_cut_that_drops_the_locks() {
    let Some(mut r) = renderer() else { return };
    let rules = Rules::default();
    let mut s = lined(1.0);
    let mut v = view_at(&r, 1.0);
    steps(&mut r, &mut v, (&s, rules), SETTLE);
    s.set_playing(true);
    let mut new = view_at(&r, 1.0);
    for f in 1..=AFTER {
        let (a, b) = (
            step(&mut r, &mut v, &s, rules),
            step(&mut r, &mut new, &s, rules),
        );
        assert!(a == b, "frame {f} of Play");
    }
}

#[test]
fn gpu_a_floating_origin_shift_keeps_the_locks() {
    let Some(mut r) = renderer() else { return };
    let mut run = |shift: bool| {
        let mut s = lined(1.0);
        s.set_playing(true);
        let mut v = view_at(&r, 1.0);
        let mut cam = eye(0.0);
        for f in 0..SETTLE + 1 {
            if shift && f == SETTLE {
                cam.position += s.shift_origin(IVec3::new(1, 0, 0));
            }
            frame(&mut r, &mut v, &s, &cam);
        }
        super::line::light(&r, taa::latest(&v.post_fx).unwrap(), (W, H))
    };
    let (shifted, still) = (run(true), run(false));
    let off = furthest(&shifted, &still);
    eprintln!("[taa] the frame of an origin shift is {off:.3} off, of a line of {GLOW}");
    assert!(
        off <= 0.02 * GLOW,
        "the shift moved the locked line: {off:.3}"
    );
}
