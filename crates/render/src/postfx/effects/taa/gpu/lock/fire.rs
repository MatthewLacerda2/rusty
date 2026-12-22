use super::super::fixture::renderer;
use super::line::{dim, lined, step, steps, view_at, FREE, GLOW, SCALES};
use crate::postfx::effects::taa::params::Rules;
use crate::{RenderView, Renderer};
use rusty_scene::Scene;

const SETTLE: u32 = 36;
/// The jitter's cycle at 0.67.
const CYCLE: u32 = 18;
/// 600 rounds a minute at 60 frames a second, for a second.
const FIRE: (u32, u32) = (6, 10);

/// The settled line's brightest pixel over a cycle: the walls outshine a thin one's mean.
fn shines(r: &mut Renderer, v: &mut RenderView, (s, rules): (&Scene, Rules)) -> f32 {
    steps(r, v, (s, rules), SETTLE);
    (0..CYCLE)
        .flat_map(|_| step(r, v, s, rules))
        .fold(0.0, f32::max)
}

/// The brightest pixel between flashes, and on one, of a line lit for a frame every `every`.
fn between(
    r: &mut Renderer,
    v: &mut RenderView,
    (s, rules): (&mut Scene, Rules),
    (unlit, (every, n)): (f32, (u32, u32)),
) -> [f32; 2] {
    let (mut most, mut lit) = (0.0f32, 0.0f32);
    for _ in 0..n {
        dim(s, GLOW);
        lit = step(r, v, s, rules).into_iter().fold(lit, f32::max);
        dim(s, unlit);
        for _ in 1..every {
            most = step(r, v, s, rules).into_iter().fold(most, f32::max);
        }
    }
    [most, lit]
}

/// Per scale, the flash frames' brightest pixel over the same without locks.
fn no_brighter_than_unlocked(
    scales: &[f32],
    (thick, unlit): (f32, f32),
    beat: (u32, u32),
) -> Vec<f32> {
    let Some(mut r) = renderer() else {
        return Vec::new();
    };
    let mut on_flash = Vec::new();
    let mut s = lined(thick);
    dim(&mut s, unlit);
    for &scale in scales {
        let (mut a, mut b) = (view_at(&r, scale), view_at(&r, scale));
        let on = Rules::default();
        let steady = shines(&mut r, &mut a, (&s, on));
        let [held, lit] = between(&mut r, &mut a, (&mut s, on), (unlit, beat));
        let after = shines(&mut r, &mut a, (&s, on));
        let lost = shines(&mut r, &mut b, (&s, FREE));
        let [free, lit_free] = between(&mut r, &mut b, (&mut s, FREE), (unlit, beat));
        let line = format!("at {scale}, {thick} px at {unlit}, lit {beat:?}");
        eprintln!("[taa] {line}: {held:.3} between flashes, {free:.3} without locks; on one {lit:.3}, {lit_free:.3}; settled {steady:.3}, then {after:.3}");
        assert!(held <= 1.5 * free, "{line}: {held:.3} against {free:.3}");
        on_flash.push(lit / lit_free);
        assert!((after / steady - 1.0).abs() < 0.1, "{line}: it settles");
        let gained = steady / lost;
        assert!(
            gained > 1.2 || unlit < 0.05,
            "{line}: the lock holds it, {gained:.2}"
        );
    }
    on_flash
}

#[test]
fn gpu_a_bright_line_lit_for_one_frame_keeps_only_its_own_light() {
    let flash = no_brighter_than_unlocked(&[1.0], (0.3, 0.1), (19, 4));
    assert!(flash.iter().all(|f| *f <= 1.5), "{flash:?}");
}

#[test]
fn gpu_automatic_fire_on_a_bright_line_shows_nothing_between_flashes() {
    no_brighter_than_unlocked(&SCALES, (0.3, 0.1), FIRE);
}

#[test]
fn gpu_automatic_fire_on_a_dark_line_shows_nothing_between_flashes() {
    let flash = no_brighter_than_unlocked(&SCALES, (0.4, 0.02), FIRE);
    assert!(flash.iter().all(|f| *f <= 1.5), "{flash:?}");
}
