//! Whether a scene's live document may differ from its recorded text, without building it: the
//! entities written since the record, and a fingerprint of the rest. Never a miss: an id no one
//! scene holds marks every scene; `true` stays until the next record.

use std::cell::{Cell, RefCell};

use rusty_ecs::DocumentCursors;

use crate::revision::Revision;
use crate::runtime::membership::Member;
use crate::Scene;

impl Scene {
    /// Rebuilt from its live document: its edits stay unsaved.
    pub fn keep_edited(&self, path: &str) {
        if let Some(record) = self.disk_text.last.borrow().get(path) {
            record.mark.keep_edited();
        }
    }

    /// A part of the file (its lighting block): other edits stay unsaved.
    pub fn rerecord_disk_text(&self, path: &str, text: String, alone: bool) {
        let record = self.fresh(text, self.edited_since_recorded(path));
        match alone {
            true => self.disk_text.record(path, record),
            false => self.disk_text.record_also(path, record),
        }
    }

    /// `false`: the live document is the text, the selection aside (`io::edited`).
    pub fn edited_since_recorded(&self, path: &str) -> bool {
        let last = self.disk_text.last.borrow();
        last.get(path).is_none_or(|r| r.mark.edited(self, path))
    }

    /// A scene joining or leaving the set edits no other.
    pub fn keeping_marks<R>(&mut self, change: impl FnOnce(&mut Self) -> R) -> R {
        let paths: Vec<String> = self.disk_text.last.borrow().keys().cloned().collect();
        let was: Vec<(String, bool)> = paths
            .into_iter()
            .map(|path| {
                let edited = self.edited_since_recorded(&path);
                (path, edited)
            })
            .collect();
        let out = change(self);
        for (path, edited) in was {
            let mark = Mark::open(self, edited);
            if let Some(record) = self.disk_text.last.borrow_mut().get_mut(&path) {
                record.mark = mark;
            }
        }
        out
    }
}

#[derive(Clone)]
pub(super) struct Mark {
    since: RefCell<DocumentCursors>,
    rest: Rest,
    edited: Cell<bool>,
}

impl Mark {
    pub(super) fn open(scene: &Scene, edited: bool) -> Self {
        Self {
            since: RefCell::new(DocumentCursors::open(&scene.world)),
            rest: Rest::of(scene),
            edited: Cell::new(edited),
        }
    }

    fn keep_edited(&self) {
        self.edited.set(true);
    }

    pub(super) fn edited(&self, scene: &Scene, path: &str) -> bool {
        if self.edited.get() {
            return true;
        }
        let written = self.since.borrow_mut().read(&scene.world);
        let edited = match written {
            None => true,
            Some(ids) => ids.into_iter().any(|id| holds(scene, id, path)),
        };
        let edited = edited || Rest::of(scene) != self.rest;
        self.edited.set(edited);
        edited
    }
}

fn holds(scene: &Scene, id: u32, path: &str) -> bool {
    if scene.loaded.handles().is_empty() {
        return true;
    }
    // A move between scenes stamps the old parent, or changes the roots `Rest` holds.
    match scene.member_of(id) {
        Some(Member::Scene(Some(handle))) => scene.loaded.path_of(handle) == Some(path),
        Some(Member::Scene(None)) | Some(Member::DontDestroyOnLoad) | None => true,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Rest {
    hash: u64,
    materials: Revision,
    lightmaps: Revision,
}

impl Rest {
    fn of(scene: &Scene) -> Self {
        let rest = (
            scene.settings(),
            &scene.layers,
            &scene.collision_matrix,
            &scene.meshes,
            &scene.probes,
            &scene.reflection_probes,
            scene.loaded.shape(),
        );
        let bytes = serde_json::to_vec(&rest).unwrap_or_default();
        Self {
            hash: rusty_core::hash::content(&bytes),
            materials: scene.materials.revision(),
            lightmaps: scene.lightmaps.revision(),
        }
    }
}
