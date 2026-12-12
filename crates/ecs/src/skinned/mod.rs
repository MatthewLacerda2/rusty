//! The meshes with a skeleton and the bones those list, kept by a `Mesh` change cursor so a
//! fixed-tick system walks only them: a quiet tick costs one comparison, a changed mesh one
//! lookup, a rewound or replaced World one column walk.

#[cfg(test)]
mod tests;

use std::collections::BTreeSet;

use super::changes::{Changes, Cursor};
use super::world::World;
use rusty_components::MeshComponent;

#[derive(Default)]
pub(crate) struct SkinnedIndex {
    mesh: Option<Cursor<MeshComponent>>,
    owners: BTreeSet<u32>,
    bones: BTreeSet<u32>,
    #[cfg(test)]
    walks: u64,
}

fn skinned(mesh: &MeshComponent) -> bool {
    !mesh.skeleton.bones.is_empty()
}

impl World {
    /// The meshes with a skeleton, ascending by id.
    pub fn skinned_owners(&mut self) -> &BTreeSet<u32> {
        self.refresh_skinned();
        &self.skinned.owners
    }

    /// Every slot those skeletons list, ascending by id, under its owner or not (a caller
    /// still checks it is a bone); a destroyed one lingers until its owner's Mesh changes.
    pub fn skeleton_bones(&mut self) -> &BTreeSet<u32> {
        self.refresh_skinned();
        &self.skinned.bones
    }

    fn refresh_skinned(&mut self) {
        let mut kept = std::mem::take(&mut self.skinned);
        let changes = match kept.mesh.as_mut() {
            Some(cursor) if self.quiet(cursor) => {
                self.skinned = kept;
                return;
            }
            Some(cursor) => self.changes(cursor),
            None => Changes::Rebuild,
        };
        let relisted = match changes {
            Changes::Rebuild => {
                kept.mesh = Some(self.change_cursor());
                kept.owners = self.ids_with_mesh_where(skinned).into_iter().collect();
                #[cfg(test)]
                {
                    kept.walks += 1;
                }
                true
            }
            Changes::Ids(ids) => ids.into_iter().fold(false, |any, id| {
                let now = self.mesh(id).is_some_and(|m| skinned(&m));
                let was = match now {
                    true => !kept.owners.insert(id),
                    false => kept.owners.remove(&id),
                };
                any | now | was
            }),
        };
        if relisted {
            let listed = |&o: &u32| self.mesh(o).map(|m| m.skeleton.bones.clone());
            let slots = kept.owners.iter().filter_map(listed).flatten();
            kept.bones = slots.flatten().collect();
        }
        self.skinned = kept;
    }

    /// A test hook: the column walks the kept skinned index has paid.
    #[cfg(test)]
    pub(crate) fn skinned_walks(&self) -> u64 {
        self.skinned.walks
    }
}
