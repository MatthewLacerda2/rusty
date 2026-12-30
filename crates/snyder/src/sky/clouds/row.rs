use std::f64::consts::TAU;

use glam::Vec4;

use super::{Clouds, Veil};
use crate::sky::air::toward;

/// The most to a row: a cloud's finest lump is over three of them wide.
const MARCHES: u32 = 4096;

/// One row of a panorama, marched as often as it is long on the sphere.
pub struct Row {
    marched: Vec<Vec4>,
    width: u32,
}

impl Row {
    pub fn new(clouds: &Clouds, down: f64, width: u32) -> Self {
        let count = (f64::from(width.min(MARCHES)) * down.sin()).ceil().max(4.0) as u32;
        let marched = (0..count).map(|i| {
            let round = TAU * ((f64::from(i) + 0.5) / f64::from(count) - 0.5);
            let veil = clouds.over(toward(down, round));
            veil.light.extend(veil.left)
        });
        Self {
            marched: marched.collect(),
            width,
        }
    }

    pub fn at(&self, x: u32) -> Veil {
        let count = self.marched.len();
        let at = (f64::from(x) + 0.5) / f64::from(self.width) * count as f64 - 0.5;
        let low = at.floor();
        let first = (low as i64).rem_euclid(count as i64) as usize;
        let next = self.marched[(first + 1) % count];
        let veil = self.marched[first].lerp(next, (at - low) as f32);
        Veil {
            left: veil.w,
            light: veil.truncate(),
        }
    }
}
