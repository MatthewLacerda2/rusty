//! The notes the editor's unsaved mark reads: an edit landed (`super`), and a full save.

use std::cell::Cell;

use crate::Scene;

/// A full save (`rusty_edit::save_to_file`, any caller) since the editor looked, and whether
/// an edit landed after it; a `Cell`, as the save takes `&Scene`.
#[derive(Clone, Debug, Default)]
pub struct Saves(Cell<Option<bool>>);

impl Scene {
    /// Since the last call: any counted entity write in an edit window is an edit, even one
    /// that ends where it began (a slider dragged back); a setting counts once it differs.
    pub fn take_edited(&mut self) -> bool {
        std::mem::take(&mut self.edits.edited)
    }

    /// Whether an edit landed since `take_edited`, without taking it.
    pub(crate) fn edit_landed(&self) -> bool {
        self.edits.edited
    }

    /// An unrecorded write only a full save keeps: an edit.
    pub fn mark_unsaved(&mut self) {
        self.note_edit();
    }

    pub fn note_saved(&self) {
        self.disk_text.saves.0.set(Some(false));
    }

    pub fn take_saved(&mut self) -> Option<bool> {
        self.disk_text.saves.0.take()
    }

    pub(super) fn note_edit(&mut self) {
        self.edits.edited = true;
        if self.disk_text.saves.0.get().is_some() {
            self.disk_text.saves.0.set(Some(true));
        }
    }
}
