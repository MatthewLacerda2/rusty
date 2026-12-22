use super::super::fixture::renderer;
use super::line::{dim, lined, step, steps, view_at, GLOW, SCALES};
use crate::postfx::effects::taa::params::Rules;
use crate::Renderer;

/// Between flashes: longer than a lock remembers, and each meets the jitter at another phase.
const APART: u32 = 19;
const FLASHES: u32 = 6;
/// Of the flash's light: gone to the eye.
const GONE: f32 = 0.01 * GLOW;

/// The most light on screen the frame after a line `thick` pixels thick, `unlit` until then, was
/// lit for `lit` frames, and how many frames it showed.
fn after_glow(r: &mut Renderer, scale: f32, (thick, unlit, lit): (f32, f32, u32)) -> (f32, u32) {
    let rules = Rules::default();
    let brightest = |image: Vec<f32>| image.into_iter().fold(0.0, f32::max);
    let mut s = lined(thick);
    let mut v = view_at(r, scale);
    let (mut most, mut frames) = (0.0f32, 0);
    for _ in 0..FLASHES {
        dim(&mut s, unlit);
        steps(r, &mut v, (&s, rules), APART);
        dim(&mut s, GLOW);
        let flash = brightest(steps(r, &mut v, (&s, rules), lit));
        assert!(flash > GONE, "the flash showed: {flash:.3}");
        dim(&mut s, unlit);
        for f in 1..=4 {
            let glow = brightest(step(r, &mut v, &s, rules));
            most = most.max(if f == 1 { glow } else { 0.0 });
            frames = frames.max(if glow > GONE { f } else { 0 });
        }
    }
    (most, frames)
}

#[test]
fn gpu_a_line_lit_for_a_moment_goes_dark_with_its_light() {
    let Some(mut r) = renderer() else { return };
    // A line as dark as the wall behind it, then one that was a dark line before its flash.
    // Three frames are long enough for the jitter to miss a thin one within its flash.
    let cases = [((1.0, 0.02, 1), 0), ((0.4, 0.0, 1), 0), ((0.4, 0.02, 3), 2)];
    for scale in SCALES {
        for (case, allowed) in cases {
            let (most, frames) = after_glow(&mut r, scale, case);
            eprintln!("[taa] at {scale}, {case:?}: {most:.3} the frame after, shown {frames}");
            assert!(frames <= allowed, "at {scale}, {case:?}: {frames} frames");
        }
    }
}
