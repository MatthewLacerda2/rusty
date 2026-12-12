//! A backup's frame half: a lone scene's documents kept between backups, finished on the
//! writer's thread into a save's bytes; of several loaded scenes, those the unsaved mark names.

use std::sync::Arc;

use rusty_ecs::{Documents, Refreshed, SavedDocuments};
use rusty_scene::{Scene, SceneData};

use crate::serialize::SceneRest;

#[derive(Default)]
pub struct Gather {
    kept: Option<SavedDocuments>,
    last: Option<Refreshed>,
}

pub struct Pending {
    /// `None`: a scene never saved.
    pub scene: Option<String>,
    /// `scene`'s recorded text; `None`: written whatever it holds.
    pub(super) recorded: Option<Arc<str>>,
    document: Document,
}

enum Document {
    Lone {
        order: Vec<u32>,
        entities: Documents,
        rest: SceneRest,
    },
    Built(SceneData),
}

impl Pending {
    pub fn finish(self) -> SceneData {
        let mut data = match self.document {
            Document::Lone {
                order,
                entities,
                rest,
            } => rest.finish(SavedDocuments::in_order(&entities, &order)),
            Document::Built(data) => data,
        };
        crate::io::relative_scripts(&mut data);
        data
    }
}

impl Gather {
    /// A scene the unsaved mark reads as saved is skipped: its document is its file.
    pub fn unsaved(&mut self, scene: &Scene, current: Option<&str>) -> Vec<Pending> {
        if scene.loaded.active_of_set().is_some() {
            self.kept = None;
            return members(scene);
        }
        if current.is_some_and(|path| !scene.edited_since_recorded(path)) {
            return Vec::new();
        }
        let world = &scene.world;
        let last = match &mut self.kept {
            Some(kept) => kept.refresh(world),
            None => {
                self.kept = Some(SavedDocuments::open(world));
                Refreshed::All
            }
        };
        self.last = Some(last);
        let Some(kept) = &self.kept else {
            return Vec::new();
        };
        let document = Document::Lone {
            order: world.ids().to_vec(),
            entities: kept.documents(),
            rest: SceneRest::of(scene),
        };
        vec![Pending {
            scene: current.map(str::to_string),
            recorded: current.and_then(|path| scene.shared_disk_text_at(path)),
            document,
        }]
    }

    pub fn last_read(&self) -> Option<Refreshed> {
        self.last
    }
}

/// Those the mark reads edited, built for the writer to compare (an Undo marks every scene).
fn members(scene: &Scene) -> Vec<Pending> {
    let mut unsaved = Vec::new();
    for handle in scene.loaded.handles() {
        let path = scene.loaded.path_of(handle).map(str::to_string);
        if path
            .as_deref()
            .is_some_and(|p| !scene.edited_since_recorded(p))
        {
            continue;
        }
        let Some(doc) = crate::scenes::document::document(scene, handle) else {
            continue;
        };
        unsaved.push(Pending {
            recorded: path.as_deref().and_then(|p| scene.shared_disk_text_at(p)),
            scene: path,
            document: Document::Built(doc.data),
        });
    }
    unsaved
}
