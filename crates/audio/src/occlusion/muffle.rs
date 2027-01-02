use rusty_acoustics::{gain, OCCLUDED_GAIN, WALL_LOSS};

use super::FADE_SECONDS;
use crate::mixer::settings::LOW_PASS_OFF;

/// Decibels an octave, past [`WALL_LOSS`].
const OCTAVE_LOSS: f32 = 9.0;
/// From an open cutoff to [`super::OCCLUDED_CUTOFF`], and to 200 Hz, the lowest.
const WALL_OCTAVES: f32 = 4.781_36;
const MOST_OCTAVES: f32 = 6.781_36;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Muffle {
    /// Share of the rays.
    pub blocked: f32,
    /// Of the gain.
    pub taken: f32,
    /// Under an open cutoff.
    pub octaves: f32,
}

impl Muffle {
    /// One ray's. Up to [`WALL_LOSS`], cutoff and gain pair as they do over partly blocked rays.
    pub fn by(loss: f32) -> Self {
        if loss <= 0.0 {
            return Self::default();
        }
        let walls = loss / WALL_LOSS;
        let taken = 1.0 - gain(loss);
        let octaves = if walls <= 1.0 {
            WALL_OCTAVES * taken / (1.0 - OCCLUDED_GAIN)
        } else {
            WALL_OCTAVES + (loss - WALL_LOSS) / OCTAVE_LOSS
        };
        Self {
            blocked: 1.0,
            taken,
            octaves: octaves.min(MOST_OCTAVES),
        }
    }

    pub fn mean(rays: &[Self]) -> Self {
        let n = rays.len().max(1) as f32;
        let mean = |of: fn(&Self) -> f32| rays.iter().map(of).sum::<f32>() / n;
        Self {
            blocked: mean(|m| m.blocked),
            taken: mean(|m| m.taken),
            octaves: mean(|m| m.octaves),
        }
    }

    #[must_use]
    pub fn scaled(self, by: f32) -> Self {
        Self {
            blocked: self.blocked * by,
            taken: self.taken * by,
            octaves: self.octaves * by,
        }
    }

    pub fn gain(&self) -> f32 {
        1.0 - self.taken
    }

    pub fn cutoff(&self) -> f32 {
        LOW_PASS_OFF * (-self.octaves).exp2()
    }

    #[must_use]
    pub fn towards(self, to: Self, dt: f32) -> Self {
        let off = Self {
            blocked: to.blocked - self.blocked,
            taken: to.taken - self.taken,
            octaves: to.octaves - self.octaves,
        };
        let heard = off.octaves.abs() / MOST_OCTAVES;
        let far = off.blocked.abs().max(off.taken.abs()).max(heard);
        let reach = dt.max(0.0) / FADE_SECONDS;
        if far <= reach {
            return to;
        }
        let part = off.scaled(reach / far);
        Self {
            blocked: self.blocked + part.blocked,
            taken: self.taken + part.taken,
            octaves: self.octaves + part.octaves,
        }
    }
}

#[cfg(test)]
#[path = "muffle_tests.rs"]
mod muffle_tests;
