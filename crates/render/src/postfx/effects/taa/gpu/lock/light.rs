use super::super::fixture::{big_view, eye, frame, renderer};
use super::line::{light, lined, mean, steps, view_at, wall, FREE, SCALES};
use crate::motion::gpu_fixture::{H, W};
use crate::postfx::effects::taa::params::Rules;
use crate::Renderer;
use rusty_scene::Scene;

const SETTLE: u32 = 64;
/// The jitter's cycle at 0.67.
const CYCLE: u32 = 18;
const NEAR: f32 = 0.1;

fn reference(r: &mut Renderer, thick: f32) -> f32 {
    let mut s = lined(thick);
    let cam = s.find_entity_by_name("Camera").unwrap();
    s.world.camera_mut(cam).unwrap().taa_active = false;
    let mut v = big_view(r, 2);
    frame(r, &mut v, &s, &eye(0.0));
    mean(&light(r, &v.post_fx.scene_hdr.texture, (2 * W, 2 * H)))
}

fn faintest_column(image: &[f32]) -> f32 {
    let column = |x: u32| (0..H).map(|y| image[(y * W + x) as usize]).sum::<f32>();
    (4..W - 4).map(column).fold(f32::MAX, f32::min)
}

/// The settled frames' mean light, and their faintest column's over an even line's.
pub(super) fn settled(r: &mut Renderer, s: &Scene, scale: f32, rules: Rules) -> (f32, f32) {
    let mut v = view_at(r, scale);
    steps(r, &mut v, (s, rules), SETTLE);
    let (mut sum, mut gap) = (0.0, f32::MAX);
    for _ in 0..CYCLE {
        let image = steps(r, &mut v, (s, rules), 1);
        sum += mean(&image) / CYCLE as f32;
        gap = gap.min(faintest_column(&image));
    }
    (sum, gap / (sum * H as f32))
}

#[test]
fn gpu_a_bright_line_a_pixel_wide_keeps_its_light_and_has_no_gaps() {
    let Some(mut r) = renderer() else { return };
    let whole = reference(&mut r, 1.0);
    let mut v = view_at(&r, 1.0);
    let dark = mean(&steps(&mut r, &mut v, (&wall(), FREE), 2));
    assert!(whole > 5.0 * dark, "the line lights the frame");
    let s = lined(1.0);
    for scale in SCALES {
        let (kept, gap) = settled(&mut r, &s, scale, Rules::default());
        let (lost, broken) = settled(&mut r, &s, scale, FREE);
        eprintln!(
            "[taa] a pixel-wide line at {scale}: {:.2} of the 2x reference's light, its faintest \
             column {gap:.2} of an even one; without locks {:.2} and {broken:.2}",
            kept / whole,
            lost / whole
        );
        assert!((kept / whole - 1.0).abs() <= NEAR, "at {scale}");
        assert!(gap >= 0.6, "at {scale}, a gap: {gap:.2}");
        assert!(lost < 0.8 * whole, "at {scale}, the case loses light");
    }
}
