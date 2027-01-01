//! What a wall takes of a sound, for the ear and for enemies.

/// Behind a wall of no thickness that blocks fully.
pub const OCCLUDED_GAIN: f32 = 0.35;

/// Decibels to [`OCCLUDED_GAIN`].
pub const WALL_LOSS: f32 = 9.118_64;

/// Decibels a metre of concrete takes past [`WALL_LOSS`], unless the audio is set otherwise.
pub const LOSS_PER_METRE: f32 = 12.0;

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

pub fn gain(loss: f32) -> f32 {
    OCCLUDED_GAIN.powf(loss / WALL_LOSS)
}

#[cfg(test)]
#[path = "walls_tests.rs"]
mod walls_tests;
