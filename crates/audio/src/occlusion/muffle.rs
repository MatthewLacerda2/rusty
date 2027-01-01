use super::{FADE_SECONDS, OCCLUDED_GAIN};
use crate::mixer::settings::LOW_PASS_OFF;

/// Decibels an octave, past [`WALL_LOSS`].
const OCTAVE_LOSS: f32 = 9.0;
/// From an open cutoff to [`super::OCCLUDED_CUTOFF`], and to 200 Hz, the lowest.
const WALL_OCTAVES: f32 = 4.781_36;
const MOST_OCTAVES: f32 = 6.781_36;
/// Metres.
const TOUCH: f32 = 1e-3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Solid {
    /// Metres along the ray; equal for a sheet.
    pub enter: f32,
    pub exit: f32,
    /// Times the stretch, its thickness head on.
    pub slant: f32,
    /// `PhysicsMaterial::sound_blocking`, above 0.
    pub blocking: f32,
}

/// Decibels to [`OCCLUDED_GAIN`].
pub const WALL_LOSS: f32 = 9.118_64;

/// One ray's, in decibels: the most blocking material's once, then each metre's.
pub fn loss(solids: &mut [Solid], per_metre: f32) -> f32 {
    solids.sort_by(|a, b| {
        let by_exit = || a.exit.total_cmp(&b.exit);
        let by_enter = a.enter.total_cmp(&b.enter).then_with(by_exit);
        by_enter.then_with(|| a.blocking.total_cmp(&b.blocking))
    });
    let most = solids.iter().map(|s| s.blocking).fold(0.0, f32::max);
    let (mut thick, mut rest) = (0.0, &*solids);
    while let Some(first) = rest.first() {
        let mut end = first.exit;
        let touching = |s: &&Solid| {
            let touches = s.enter <= end + TOUCH;
            end = end.max(s.exit);
            touches
        };
        let (piece, after) = rest.split_at(rest.iter().take_while(touching).count());
        // A wall in pieces is met at the first solid face.
        let face = piece.iter().find(|s| s.exit > s.enter).unwrap_or(first);
        thick += face.slant * blocked_metres(piece);
        rest = after;
    }
    WALL_LOSS * most + per_metre * thick
}

/// Each metre of `solids` once, times the highest blocking there.
fn blocked_metres(solids: &[Solid]) -> f32 {
    if let [one] = solids {
        return one.blocking * (one.exit - one.enter);
    }
    let mut cuts: Vec<f32> = solids.iter().flat_map(|s| [s.enter, s.exit]).collect();
    cuts.sort_by(f32::total_cmp);
    let stretch = |cut: &[f32]| {
        let over = solids
            .iter()
            .filter(|s| s.enter <= cut[0] && s.exit >= cut[1]);
        (cut[1] - cut[0]) * over.map(|s| s.blocking).fold(0.0, f32::max)
    };
    cuts.windows(2).map(stretch).sum()
}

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
        let taken = 1.0 - OCCLUDED_GAIN.powf(walls);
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
