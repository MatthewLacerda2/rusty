use std::f64::consts::{FRAC_PI_2, PI, TAU};

use glam::DVec3;

use super::{Air, DISC_RADIUS, SUN_INTENSITY};

/// The face of the sun or moon, dimmed by the air at each height and cut by the horizon. Over the
/// whole sky it adds up to the light it casts.
pub struct Disc<'a> {
    air: &'a Air,
    light: DVec3,
    face: f64,
}

/// A patch of sky in radians: from the zenith down, and round from +X toward +Z.
pub struct Patch {
    pub down: [f64; 2],
    pub round: [f64; 2],
}

/// Samples to a disc's radius, and the fewest to a patch's side.
const FINE: f64 = 16.0;
const FEWEST: usize = 6;

const STRIPS: usize = 32;

impl Air {
    /// The mean over a disc's face: a low one is much brighter at its top.
    pub(super) fn shown(&self, height: f64) -> DVec3 {
        let under = (-(height + self.dip()) / DISC_RADIUS)
            .clamp(-1.0, 1.0)
            .asin();
        let step = (FRAC_PI_2 - under) / STRIPS as f64;
        let strips = (0..STRIPS).map(|i| {
            let (across, wide) = (under + step * (i as f64 + 0.5)).sin_cos();
            let up = (height + DISC_RADIUS * across).sin();
            self.tables.transmittance.toward(self.eye, up) * wide * wide
        });
        strips.sum::<DVec3>() * step * 2.0 / PI
    }
}

impl<'a> Disc<'a> {
    pub(super) fn new(air: &'a Air, light: DVec3, strength: f64) -> Self {
        Self {
            air,
            light,
            face: SUN_INTENSITY * strength / (TAU * (1.0 - DISC_RADIUS.cos())),
        }
    }

    pub fn reaches(&self, down: [f64; 2]) -> bool {
        let at = self.light.y.clamp(-1.0, 1.0).acos();
        down[0] < at + DISC_RADIUS && down[1] > at - DISC_RADIUS
    }

    /// The mean over a patch, in the unit of [`super::Dome::radiance`].
    pub fn over(&self, patch: &Patch) -> DVec3 {
        self.over_shaded(patch, |_| 1.0)
    }

    /// `shade` is the face's share toward a direction.
    pub fn over_shaded(&self, patch: &Patch, shade: impl Fn(DVec3) -> f64) -> DVec3 {
        let [tall, wide] = [patch.down, patch.round].map(|[from, to]| to - from);
        let middle = toward(patch.down[0] + tall / 2.0, patch.round[0] + wide / 2.0);
        let across = DISC_RADIUS + (tall + wide) / 2.0;
        if self.light.distance_squared(middle) > across * across {
            return DVec3::ZERO;
        }
        let level = middle.x.hypot(middle.z);
        let count = |side: f64| ((side * FINE / DISC_RADIUS).ceil() as usize).max(FEWEST);
        let (rows, columns) = (count(tall), count(wide * level));
        let near = 2.0 * (1.0 - DISC_RADIUS.cos());
        let horizon = -self.air.dip();
        let (mut light, mut whole) = (DVec3::ZERO, 0.0);
        for row in 0..rows {
            let down = patch.down[0] + tall * (row as f64 + 0.5) / rows as f64;
            let area = down.sin();
            whole += area * columns as f64;
            if down.cos().asin() < horizon {
                continue;
            }
            let views = (0..columns).map(|column| {
                let round = patch.round[0] + wide * (column as f64 + 0.5) / columns as f64;
                toward(down, round)
            });
            let inside: f64 = views
                .filter(|view| self.light.distance_squared(*view) <= near)
                .map(&shade)
                .sum();
            if inside > 0.0 {
                let through = self
                    .air
                    .tables
                    .transmittance
                    .toward(self.air.eye, down.cos());
                light += through * area * inside;
            }
        }
        light * self.face / whole
    }
}

/// As the sky's shader reads a panorama.
pub fn toward(down: f64, round: f64) -> DVec3 {
    let (level, up) = down.sin_cos();
    let (z, x) = round.sin_cos();
    DVec3::new(level * x, up, level * z)
}
