//! The meshes a tree traces: each with its own tree until the buffers hold it.

use std::collections::btree_map::Entry;
use std::sync::Arc;

use crate::hardware::Path;
use crate::mesh::{Extent, MeshTree};
use crate::{MeshKey, Objects, RayTree};
use rusty_components::mesh::MeshRevision;
use rusty_scene::SceneId;

type Resident<'a> = &'a dyn Fn(MeshKey) -> Option<MeshRevision>;

pub(crate) enum Where {
    Tree(MeshTree),
    /// From that scene's buffers, or those this tree's replace.
    Copy(Option<SceneId>),
    Placed,
    /// With a refused tree's buffers.
    Lost,
}

/// A mesh a tree traces.
pub struct Kept {
    pub(crate) revision: MeshRevision,
    pub(crate) extent: Extent,
    pub(crate) at: Where,
    /// Shared with a warm-up that counts on it.
    lease: Arc<()>,
}

impl Kept {
    fn new(revision: MeshRevision, extent: Extent, at: Where) -> Self {
        let lease = Arc::default();
        Self {
            revision,
            extent,
            at,
            lease,
        }
    }

    pub fn built(revision: MeshRevision, tree: MeshTree) -> Self {
        Self::new(revision, tree.extent(), Where::Tree(tree))
    }

    /// Copied on the GPU from the tree of `scene`, which [`RayTree::lends`] it.
    pub fn copied(&self, scene: SceneId) -> Self {
        Self::new(self.revision, self.extent.clone(), Where::Copy(Some(scene)))
    }

    /// While it lives, the tree keeps the mesh.
    pub fn lease(&self) -> Arc<()> {
        self.lease.clone()
    }

    pub(crate) fn is_placed(&self) -> bool {
        matches!(self.at, Where::Placed)
    }
}

impl RayTree {
    /// A mesh its buffers hold, to copy from: the shader's nodes hold where they are.
    pub fn lends(&self, mesh: MeshKey, revision: MeshRevision) -> Option<&Kept> {
        let kept = self.meshes.get(&mesh)?;
        let held = self.path() == Some(Path::Hardware) && kept.is_placed();
        (held && kept.revision == revision).then_some(kept)
    }

    /// Unless a warm-up counts on it; whether any was, or was edited.
    pub(crate) fn drop_released(&mut self, resident: Resident) -> bool {
        let gone = |(&h, k): (&MeshKey, &Kept)| {
            let gone = match resident(h) {
                Some(revision) => revision != k.revision,
                None => Arc::strong_count(&k.lease) == 1,
            };
            gone.then_some(h)
        };
        let gone: Vec<MeshKey> = self.meshes.iter().filter_map(gone).collect();
        for &mesh in &gone {
            self.meshes.remove(&mesh);
            if let Some(gpu) = &mut self.gpu {
                gpu.leave(mesh);
            }
        }
        !gone.is_empty()
    }

    /// `Some(true)` built here, `Some(false)` taken from `ahead`.
    pub(crate) fn keep_mesh(
        &mut self,
        (id, mesh): (u32, MeshKey),
        from: &mut Objects,
    ) -> Option<bool> {
        let revision = (from.revision)(mesh);
        let (Entry::Vacant(slot), Some(revision)) = (self.meshes.entry(mesh), revision) else {
            return None;
        };
        if let Some(kept) = (from.ahead)(mesh, revision) {
            slot.insert(kept);
            return Some(false);
        }
        slot.insert(Kept::built(revision, (from.build)(id, mesh)?));
        Some(true)
    }
}
