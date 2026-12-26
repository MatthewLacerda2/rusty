//! Mesh trees: kept per scene, or built ahead in a load's warm-up and taken by the first
//! tree that places the mesh.

use std::collections::btree_map::Entry;
use std::collections::BTreeMap;
use std::sync::Arc;

use super::mesh::MeshTree;
use super::{RayTree, Resident};
use crate::debug_meshes::has_geometry;
use crate::scene::{MeshHandle, RayMeshes};
use crate::{MeshId, Renderer};
use rusty_components::mesh::MeshRevision;
use rusty_scene::Scene;

pub(crate) type Prebuilt = BTreeMap<(MeshId, MeshRevision), Arc<MeshTree>>;

/// A static mesh's tree, built ahead (a load's warm-up).
pub(crate) fn prebuild(m: &rusty_components::MeshComponent) -> Option<MeshTree> {
    let geometry = has_geometry(&m.vertices, &m.indices);
    geometry.then(|| MeshTree::build(&m.vertices, &m.indices, m.index_ranges()))
}

pub(super) type Ahead<'a> = &'a mut dyn FnMut(MeshHandle, MeshRevision) -> Option<Arc<MeshTree>>;

impl Renderer {
    /// For a load's warm-up: a tree some kept scene holds is shared, else `build` makes it.
    /// Shared, not left out: a load that replaces the scene starts from an empty [`RayTree`],
    /// and a piece that leaves first takes its trees with it.
    pub(crate) fn warm_ray_tree(
        &mut self,
        (id, revision): (MeshId, MeshRevision),
        build: impl FnOnce() -> Option<MeshTree>,
    ) {
        let handle = self.retained.meshes.find(&id);
        let held = handle.and_then(|h| {
            let mut scenes = self.retained.scenes();
            scenes.find_map(|rs| rs.rays.mesh_tree(h, revision))
        });
        if let Some(tree) = held.or_else(|| build().map(Arc::new)) {
            self.retained.ray_meshes.insert((id, revision), tree);
        }
    }
}

impl RayTree {
    pub(crate) fn mesh_tree(&self, h: MeshHandle, revision: MeshRevision) -> Option<Arc<MeshTree>> {
        let (held, tree) = self.meshes.get(&h)?;
        (*held == revision).then(|| tree.clone())
    }

    /// `Some(true)` built here, `Some(false)` taken from `ahead`.
    pub(super) fn keep_mesh(
        &mut self,
        (id, mesh, shapes): (u32, MeshHandle, &RayMeshes),
        scene: &Scene,
        (resident, ahead): (Resident, Ahead),
    ) -> Option<bool> {
        let (Entry::Vacant(slot), Some(revision)) = (self.meshes.entry(mesh), resident(mesh))
        else {
            return None;
        };
        if let Some(tree) = ahead(mesh, revision) {
            slot.insert((revision, tree));
            return Some(false);
        }
        let tree = match shapes.shape(mesh) {
            Some(shape) => shape.tree(),
            None => prebuild(&*scene.world.mesh(id)?)?,
        };
        slot.insert((revision, Arc::new(tree)));
        Some(true)
    }
}

#[cfg(test)]
#[path = "ahead_gpu_tests.rs"]
mod gpu_tests;
