//! The text the engine last read or wrote at each loaded scene's file. The editor's follow
//! (`shell::editor::watch`) reloads a file changed outside the engine; one holding this
//! text is the engine's own write or no change. Interior mutability: writers take `&Scene`.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::Arc;

use crate::Scene;

#[derive(Clone, Default)]
pub struct DiskText {
    pub(super) last: RefCell<BTreeMap<String, Record>>,
    pub(crate) saves: crate::edits::Saves,
    /// The bakes beside them.
    pub(crate) bakes: super::BakeFiles,
}

#[derive(Clone)]
pub(super) struct Record {
    text: Arc<str>,
    pub(super) mark: super::edited::Mark,
}

impl DiskText {
    /// The World now stands for `path` alone.
    pub(super) fn record(&self, path: &str, record: Record) {
        let mut last = self.last.borrow_mut();
        last.clear();
        last.insert(path.to_string(), record);
    }

    pub(super) fn record_also(&self, path: &str, record: Record) {
        self.last.borrow_mut().insert(path.to_string(), record);
    }

    fn is(&self, path: &str, text: &str) -> bool {
        self.last
            .borrow()
            .get(path)
            .is_some_and(|r| *r.text == *text)
    }

    fn forget(&self) {
        self.last.borrow_mut().clear();
    }

    fn text(&self, path: &str) -> Option<Arc<str>> {
        self.last.borrow().get(path).map(|r| Arc::clone(&r.text))
    }
}

impl Scene {
    pub fn is_disk_text(&self, path: &str, text: &str) -> bool {
        self.disk_text.is(path, text)
    }

    pub fn disk_text(&self) -> DiskText {
        self.disk_text.clone()
    }

    pub fn restore_disk_text(&mut self, record: DiskText) {
        self.disk_text = record;
    }

    /// The World was rebuilt to stand for `path` unread (Reset Scene): its text as it is, so a
    /// `touch` or the editor's own Generate Lighting is no change.
    pub fn adopt_disk_text(&self, path: &str) {
        match std::fs::read_to_string(path) {
            Ok(disk) => self.disk_text.record(path, self.fresh(disk, true)),
            Err(_) => self.disk_text.forget(),
        }
    }

    pub fn record_disk_text(&self, path: &str, text: String) {
        self.disk_text.record(path, self.fresh(text, false));
    }

    /// One loaded scene's file among several: the others' records stay.
    pub fn record_disk_text_also(&self, path: &str, text: String) {
        self.disk_text.record_also(path, self.fresh(text, false));
    }

    pub(super) fn fresh(&self, text: String, edited: bool) -> Record {
        let mark = super::edited::Mark::open(self, edited);
        let text = text.into();
        Record { text, mark }
    }

    pub fn forget_disk_text_at(&self, path: &str) {
        self.disk_text.last.borrow_mut().remove(path);
    }

    pub fn disk_text_at(&self, path: &str) -> Option<String> {
        self.disk_text.text(path).map(|text| text.to_string())
    }

    /// Uncopied, for another thread.
    pub fn shared_disk_text_at(&self, path: &str) -> Option<Arc<str>> {
        self.disk_text.text(path)
    }
}
