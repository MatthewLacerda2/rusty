use super::super::fixture::renderer;
use super::line::{dim, furthest, lined, raise, step, steps, view_at, wall, FREE, GLOW, SCALES};
use crate::motion::gpu_fixture::{H, W};
use crate::postfx::effects::taa::params::Rules;
use crate::Renderer;
use rusty_scene::Scene;

const SETTLE: u32 = 32;
/// Of the line's light: gone to the eye.
const GONE: f32 = 0.01 * GLOW;

/// How many frames after `change` a settled line still shows against `after` settled.
fn lingers(r: &mut Renderer, scale: f32, change: &dyn Fn(&mut Scene), after: &Scene) -> u32 {
    let mut empty = view_at(r, scale);
    let clean = steps(r, &mut empty, (after, FREE), SETTLE);
    let mut s = lined(1.0);
    let mut v = view_at(r, scale);
    let lit = steps(r, &mut v, (&s, Rules::default()), SETTLE);
    assert!(furthest(&lit, &clean) > 0.2 * GLOW, "the line showed");
    change(&mut s);
    let mut last = 0;
    for f in 1..=SETTLE {
        let image = step(r, &mut v, &s, Rules::default());
        if furthest(&image, &clean) > GONE {
            last = f;
        }
    }
    last
}

#[test]
fn gpu_a_locked_line_taken_away_or_put_out_is_gone_in_a_few_frames() {
    let Some(mut r) = renderer() else { return };
    let mut out = lined(1.0);
    dim(&mut out, 0.0);
    for scale in SCALES {
        let away = lingers(&mut r, scale, &|s| raise(s, 900.0), &wall());
        let dark = lingers(&mut r, scale, &|s| dim(s, 0.0), &out);
        eprintln!("[taa] at {scale}: a line taken away shows {away} frames, put out {dark}");
        assert!(away <= 4 && dark <= 4, "at {scale}: {away}, {dark}");
    }
}

#[test]
fn gpu_a_moving_line_leaves_no_trail_of_locks() {
    let Some(mut r) = renderer() else { return };
    for scale in SCALES {
        for speed in [0.3, 1.0, 3.0] {
            let mut trail = |rules| {
                let mut s = lined(1.0);
                raise(&mut s, -12.0);
                let mut v = view_at(&r, scale);
                steps(&mut r, &mut v, (&s, rules), SETTLE);
                let n = (18.0 / speed) as u32;
                let mut image = Vec::new();
                for f in 1..=n {
                    raise(&mut s, -12.0 + speed * f as f32);
                    image = step(&mut r, &mut v, &s, rules);
                }
                behind(&image)
            };
            let (held, free) = (trail(Rules::default()), trail(FREE));
            eprintln!("[taa] at {scale}, {speed} px a frame: a trail of {held:.3}, {free:.3} without locks");
            assert!(held <= free + GONE, "at {scale}, {speed} px: {held:.3}");
        }
    }
}

/// The brightest pixel more than two pixels behind the line, which rose to 6 pixels up.
fn behind(image: &[f32]) -> f32 {
    let at = |x: u32| H as f32 / 2.0 - 6.0 - (x as f32 + 0.5 - W as f32 / 2.0) * 0.06;
    let pixels = (0..W).flat_map(|x| (0..H).map(move |y| (x, y)));
    pixels
        .filter(|&(x, y)| y as f32 + 0.5 > at(x) + 3.0)
        .map(|(x, y)| image[(y * W + x) as usize])
        .fold(0.0, f32::max)
}
