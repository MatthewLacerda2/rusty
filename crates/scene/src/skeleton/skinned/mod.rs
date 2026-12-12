//! The skinned mesh owners and their listed bones, kept by a `Mesh` change cursor so the fixed
//! tick walks only those: a quiet tick costs one comparison, a changed mesh one lookup, a
//! rewound or swapped World one column walk.

#[cfg(test)]
mod tests;

use std::collections::BTreeSet;

use crate::Scene;
use rusty_components::MeshComponent;
use rusty_ecs::{Changes, Cursor};

#[derive(Default)]
pub struct SkinnedIndex {
    mesh: Option<Cursor<MeshComponent>>,
    pub(super) owners: BTreeSet<u32>,
    /// Listed, under its owner or not: a caller still checks `Scene::is_bone`.
    bones: BTreeSet<u32>,
    #[cfg(test)]
    pub(crate) walks: u64,
}

impl Scene {
    /// The meshes with a skeleton, ascending by id.
    pub fn skinned_owners(&mut self) -> &BTreeSet<u32> {
        self.refresh_skinned();
        &self.skinned.owners
    }

    /// Ascending by id; a bone destroyed since lingers until its owner's mesh changes.
    pub fn listed_bone_ids(&mut self) -> &BTreeSet<u32> {
        self.refresh_skinned();
        &self.skinned.bones
    }

    fn refresh_skinned(&mut self) {
        let world = &self.world;
        let kept = &mut self.skinned;
        let changes = match kept.mesh.as_mut() {
            Some(cursor) if world.quiet(cursor) => return,
            Some(cursor) => world.changes(cursor),
            None => Changes::Rebuild,
        };
        let reskinned = match changes {
            Changes::Rebuild => {
                kept.mesh = Some(world.change_cursor());
                kept.owners = world
                    .ids_with_mesh_where(|m| !m.skeleton.bones.is_empty())
                    .into_iter()
                    .collect();
                #[cfg(test)]
                {
                    kept.walks += 1;
                }
                true
            }
            Changes::Ids(ids) => {
                let mut any = false;
                for id in ids {
                    let skinned = world.mesh(id).is_some_and(|m| !m.skeleton.bones.is_empty());
                    any |= skinned || kept.owners.contains(&id);
                    match skinned {
                        true => kept.owners.insert(id),
                        false => kept.owners.remove(&id),
                    };
                }
                any
            }
        };
        if reskinned {
            let owners = self.skinned.owners.iter();
            let bones = owners.flat_map(|&o| self.listed_bones(o)).collect();
            self.skinned.bones = bones;
        }
    }
}
