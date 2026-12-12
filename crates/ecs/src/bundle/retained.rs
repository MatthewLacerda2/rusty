//! Every entity's saved document ([`World::saved_document`]), kept by one change cursor per
//! column it reads: a read costs what changed since the last. Exact, as `despawn::index`.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use rusty_components::registry::first_class;
use rusty_components::{Entity, MaterialAsset, PrefabLink, ScriptComponent, TransformComponent};

use super::Core;
use crate::{Changes, Cursor, World};

macro_rules! document_cursors {
    ($($field:ident: $ty:ty => $kind:ident [$($acc:ident)*];)*) => {
        #[derive(Clone)]
        struct Registry {
            $($field: Cursor<$ty>,)*
        }

        impl Registry {
            fn open(world: &World) -> Self {
                Self { $($field: world.change_cursor::<$ty>(),)* }
            }

            fn read(&mut self, world: &World, ids: &mut Option<BTreeSet<u32>>) {
                $(read(world, &mut self.$field, ids);)*
            }
        }
    };
}
first_class!(document_cursors);

fn read<T: crate::Channel>(world: &World, cursor: &mut Cursor<T>, ids: &mut Option<BTreeSet<u32>>) {
    match world.changes(cursor) {
        Changes::Rebuild => *ids = None,
        Changes::Ids(more) => {
            if let Some(ids) = ids {
                ids.extend(more);
            }
        }
    }
}

/// The ids whose saved document may have changed since the last read (or since opening).
#[derive(Clone)]
pub struct DocumentCursors {
    core: Cursor<Core>,
    name: Cursor<String>,
    transform: Cursor<TransformComponent>,
    scripts: Cursor<Vec<ScriptComponent>>,
    pending_material: Cursor<MaterialAsset>,
    prefab_link: Cursor<PrefabLink>,
    registry: Registry,
}

impl DocumentCursors {
    pub fn open(world: &World) -> Self {
        Self {
            core: world.change_cursor(),
            name: world.change_cursor(),
            transform: world.change_cursor(),
            scripts: world.change_cursor(),
            pending_material: world.change_cursor(),
            prefab_link: world.change_cursor(),
            registry: Registry::open(world),
        }
    }

    /// `None`: every entity (a clear, a restore, an Undo step).
    pub fn read(&mut self, world: &World) -> Option<BTreeSet<u32>> {
        let mut ids = Some(BTreeSet::new());
        read(world, &mut self.core, &mut ids);
        read(world, &mut self.name, &mut ids);
        read(world, &mut self.transform, &mut ids);
        read(world, &mut self.scripts, &mut ids);
        read(world, &mut self.pending_material, &mut ids);
        read(world, &mut self.prefab_link, &mut ids);
        self.registry.read(world, &mut ids);
        ids
    }
}

/// Shared with the writer's thread.
pub type Documents = Arc<BTreeMap<u32, Arc<Entity>>>;

pub struct SavedDocuments {
    cursors: DocumentCursors,
    documents: Documents,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refreshed {
    All,
    Ids(usize),
}

impl SavedDocuments {
    pub fn open(world: &World) -> Self {
        let cursors = DocumentCursors::open(world);
        let mut kept = Self {
            cursors,
            documents: Documents::default(),
        };
        kept.rebuild(world);
        kept
    }

    pub fn refresh(&mut self, world: &World) -> Refreshed {
        let Some(ids) = self.cursors.read(world) else {
            self.rebuild(world);
            return Refreshed::All;
        };
        if ids.is_empty() {
            return Refreshed::Ids(0);
        }
        let documents = Arc::make_mut(&mut self.documents);
        for &id in &ids {
            match world.saved_document(id) {
                Some(doc) => documents.insert(id, Arc::new(doc)),
                None => documents.remove(&id),
            };
        }
        Refreshed::Ids(ids.len())
    }

    fn rebuild(&mut self, world: &World) {
        let ids = world.ids().iter();
        let documents = ids.filter_map(|&id| Some((id, Arc::new(world.saved_document(id)?))));
        self.documents = Arc::new(documents.collect());
    }

    pub fn documents(&self) -> Documents {
        Arc::clone(&self.documents)
    }

    /// `ids` (a World's [`World::ids`]) order, as [`World::collect_documents`].
    pub fn in_order(documents: &BTreeMap<u32, Arc<Entity>>, ids: &[u32]) -> Vec<Entity> {
        let held = ids.iter().filter_map(|id| documents.get(id));
        held.map(|doc| Entity::clone(doc)).collect()
    }
}
