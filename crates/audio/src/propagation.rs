//! How sound travels: which of the three who can set it wins, and what is in force.

use super::maestro::AudioMaestro;
pub use rusty_core::settings::audio::Propagation;

rusty_core::named_enum! {
    /// Who set the mode in force.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum PropagationSource {
        Play = "Play",
        Level = "Level",
        Game = "Game",
    }
}

/// `Audio.SetPropagation` until Stop, then the active scene's, then the game's.
pub fn in_force(
    play: Option<Propagation>,
    level: Option<Propagation>,
    game: Propagation,
) -> (Propagation, PropagationSource) {
    match (play, level) {
        (Some(mode), _) => (mode, PropagationSource::Play),
        (None, Some(mode)) => (mode, PropagationSource::Level),
        (None, None) => (game, PropagationSource::Game),
    }
}

#[derive(Default)]
pub(crate) struct Modes {
    game: Propagation,
    level: Option<Propagation>,
    play: Option<Propagation>,
    told_unbaked: bool,
}

impl Modes {
    pub fn mode(&self) -> Propagation {
        in_force(self.play, self.level, self.game).0
    }
}

impl AudioMaestro {
    /// The mode voices are heard by.
    pub fn propagation(&self) -> Propagation {
        self.occlusion.modes.mode()
    }

    /// As [`in_force`] with `level`, the active scene's as it is now.
    pub fn propagation_of(&self, level: Option<Propagation>) -> (Propagation, PropagationSource) {
        let modes = &self.occlusion.modes;
        in_force(modes.play, level, modes.game)
    }

    pub fn set_propagation(&mut self, mode: Propagation) {
        self.occlusion.modes.play = Some(mode);
    }

    pub fn set_level_propagation(&mut self, level: Option<Propagation>) {
        self.occlusion.modes.level = level;
    }

    /// Entering Play and Stop: the game's mode, and nothing left of the last run's.
    pub fn reset_propagation(&mut self, game: Propagation) {
        let level = self.occlusion.modes.level;
        self.occlusion.modes = Modes {
            game,
            level,
            ..Modes::default()
        };
    }

    /// True once a run: `Paths` is in force and there are none to hear by.
    pub fn tell_unbaked(&mut self, baked: bool) -> bool {
        let modes = &mut self.occlusion.modes;
        let tell = !baked && modes.mode() == Propagation::Paths && !modes.told_unbaked;
        modes.told_unbaked |= tell;
        tell
    }
}

#[cfg(test)]
#[path = "propagation_tests.rs"]
mod tests;
