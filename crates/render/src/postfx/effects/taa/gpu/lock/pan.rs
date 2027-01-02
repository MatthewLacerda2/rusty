use super::super::fixture::{eye, frame, renderer};
use super::line::{light, lined, mean, pixel, steps, view_at};
use crate::motion::gpu_fixture::{H, W};
use crate::postfx::effects::taa;
use crate::postfx::effects::taa::params::Rules;

const PAN: u32 = 40;
const TAIL: u32 = 16;

#[test]
fn gpu_a_line_brings_its_lock_along_as_the_view_pans() {
    let Some(mut r) = renderer() else { return };
    let s = lined(1.0);
    let mut v = view_at(&r, 0.67);
    let still = mean(&steps(&mut r, &mut v, (&s, Rules::default()), 48));
    let mut panned = 0.0;
    for f in 1..=PAN {
        let mut cam = eye(0.0);
        cam.position.y += 0.3 * f as f32 * pixel();
        frame(&mut r, &mut v, &s, &cam);
        if f > PAN - TAIL {
            let texture = taa::latest(&v.post_fx).unwrap();
            panned += mean(&light(&r, texture, (W, H))) / TAIL as f32;
        }
    }
    let kept = panned / still;
    eprintln!("[taa] a line panned at 0.67 keeps {kept:.2} of its light");
    assert!(
        kept > 0.75,
        "{kept:.2}: every pixel it crossed started over"
    );
}
