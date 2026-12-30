use std::f64::consts::PI;
use std::ops::Range;

use glam::{DVec3, Vec3};

use super::Splat;
use crate::image_buf::Size;
use crate::sky::air::toward;

/// A cone one row in radius, which always holds the middle of a texel.
pub fn spread(star: DVec3, light: DVec3, size: Size, into: &mut Vec<Splat>) {
    let step = PI / f64::from(size.height);
    let down = star.y.clamp(-1.0, 1.0).acos();
    let round = star.z.atan2(star.x) + PI;
    let first = into.len();
    let mut whole = 0.0;
    for y in around(down / step, 1.0, size.height) {
        let y = y as u32;
        let middle = (f64::from(y) + 0.5) * step;
        let area = step * step * middle.sin();
        // A chord across the parallel is at least a third of its arc.
        let reach = 1.6 / middle.sin().min(down.sin()).max(1e-9);
        for x in columns(round / step, reach, size.width) {
            let view = toward(middle, (f64::from(x) + 0.5) * step - PI);
            let share = 1.0 - view.distance(star) / step;
            if share > 0.0 {
                whole += share * area;
                into.push(Splat {
                    y,
                    x,
                    light: Vec3::splat(share as f32),
                });
            }
        }
    }
    let light = (light / whole).as_vec3();
    into[first..]
        .iter_mut()
        .for_each(|splat| splat.light *= light);
}

fn around(at: f64, reach: f64, end: u32) -> Range<i64> {
    let from = (at - reach - 0.5).floor().max(0.0) as i64;
    from..((at + reach + 0.5).ceil() as i64).min(i64::from(end))
}

/// The columns about `at`, once each, over the seam behind the panorama's edge.
fn columns(at: f64, reach: f64, width: u32) -> impl Iterator<Item = u32> {
    let wide = i64::from(width);
    let from = (at - reach - 0.5).floor().max(-f64::from(width)) as i64;
    let count = ((2.0 * reach + 2.0).ceil() as i64).min(wide);
    let from = if count == wide { 0 } else { from };
    (from..from + count).map(move |x| x.rem_euclid(wide) as u32)
}
