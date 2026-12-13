//! Whether an edit landed, for the unsaved mark: an entity write (`World::writes`) or a changed
//! setting inside the editor's window (`begin_edits` … `commit_edits`). Writes between windows
//! (the sim, a bake under `unrecorded`) are none.

mod level;
mod saves;
pub use saves::Saves;

#[cfg(test)]
mod tests;

use crate::Scene;
use level::SceneLevel;

#[derive(Debug, Default)]
pub struct EditWindow {
    /// `None` while paused.
    resumed_at: Option<u64>,
    wrote: bool,
    open: bool,
    level: Option<SceneLevel>,
    edited: bool,
}

impl Scene {
    /// Play weighs no setting.
    pub fn begin_edits(&mut self) {
        if !self.is_playing() && !self.edits.open {
            self.edits.open = true;
            self.rebaseline_level();
        }
        self.edits.resumed_at = Some(self.world.writes());
    }

    /// Play, which commits nothing, weighs the writes here, before the sim runs.
    pub fn pause_edits(&mut self) {
        if let Some(at) = self.edits.resumed_at.take() {
            self.edits.wrote |= self.world.writes() != at;
        }
        if self.is_playing() && std::mem::take(&mut self.edits.wrote) {
            self.note_edit();
        }
    }

    pub fn commit_edits(&mut self) -> bool {
        self.pause_edits();
        let wrote = std::mem::take(&mut self.edits.wrote);
        if !std::mem::take(&mut self.edits.open) || self.is_playing() {
            return false;
        }
        let level = self.level_changed();
        if level {
            self.edits.level = None;
        }
        if wrote || level {
            self.note_edit();
        }
        wrote || level
    }

    /// An open window closes first and reopens after, so a mid-drag bake joins neither half.
    pub fn unrecorded<R>(&mut self, f: impl FnOnce(&mut Self) -> R) -> R {
        let (open, resumed) = (self.edits.open, self.edits.resumed_at.is_some());
        self.commit_edits();
        let out = f(self);
        if open {
            self.begin_edits();
            if !resumed {
                self.pause_edits();
            }
        }
        out
    }

    pub fn forget_edits(&mut self) {
        self.edits = EditWindow::default();
    }

    pub(crate) fn forget_edits_keeping_edited(&mut self) {
        let edited = self.edits.edited;
        self.forget_edits();
        self.edits.edited = edited;
    }

    fn rebaseline_level(&mut self) {
        let held = self.edits.level.as_ref();
        if !held.is_some_and(|level| level.matches(self)) {
            self.edits.level = Some(SceneLevel::capture(self));
        }
    }

    fn level_changed(&self) -> bool {
        let held = self.edits.level.as_ref();
        held.is_some_and(|level| !level.matches(self))
    }
}
