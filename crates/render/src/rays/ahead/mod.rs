//! Mesh trees: a scene's until its buffers hold them, or built ahead in a load's warm-up.

use std::collections::btree_map::Entry;
use std::collections::BTreeMap;
use std::sync::{Arc, Weak};

use super::mesh::{Extent, MeshTree};
use super::{Path, RayTree, Resident};
use crate::debug_meshes::has_geometry;
use crate::scene::{MeshHandle, RayMeshes};
use crate::{MeshId, Renderer};
use rusty_components::mesh::MeshRevision;
use rusty_scene::{Scene, SceneId};

pub(crate) fn prebuild(m: &rusty_components::MeshComponent) -> Option<MeshTree> {
    let geometry = has_geometry(&m.vertices, &m.indices);
    geometry.then(|| MeshTree::build(&m.vertices, &m.indices, m.index_ranges()))
}

pub(super) fn source_tree(
    (id, mesh, shapes): (u32, MeshHandle, &RayMeshes),
    scene: &Scene,
) -> Option<MeshTree> {
    match shapes.shape(mesh) {
        Some(shape) => Some(shape.tree()),
        None => prebuild(&*scene.world.mesh(id)?),
    }
}

pub(super) enum Where {
    Tree(MeshTree),
    /// From that scene's buffers, or those this tree's replace.
    Copy(Option<SceneId>),
    Placed,
    /// With a refused tree's buffers.
    Lost,
}

pub(super) struct Kept {
    pub revision: MeshRevision,
    pub extent: Extent,
    pub at: Where,
    /// Shared with a warm-up that counts on it.
    pub lease: Arc<()>,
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

    pub fn is_placed(&self) -> bool {
        matches!(self.at, Where::Placed)
    }
}

pub(crate) enum Ready {
    Built(MeshTree),
    /// By that scene, while this is.
    Held {
        scene: SceneId,
        _lease: Arc<()>,
    },
}

#[derive(Default)]
pub(crate) struct Prebuilt {
    load: Weak<()>,
    pub trees: BTreeMap<(MeshId, MeshRevision), Ready>,
}

impl Prebuilt {
    pub(crate) fn of(load: &Arc<()>) -> Self {
        Self {
            load: Arc::downgrade(load),
            ..Self::default()
        }
    }

    pub(super) fn settle(&mut self) {
        if self.load.strong_count() == 0 {
            self.trees.clear();
        }
    }
}

pub(super) type Ahead<'a> = &'a mut dyn FnMut(MeshHandle, MeshRevision) -> Option<Kept>;

impl Renderer {
    /// For a load's warm-up. One a kept scene's buffers hold is copied from them; the shader's
    /// nodes hold where they are, so there it is built again.
    pub(crate) fn warm_ray_tree(
        &mut self,
        (id, revision): (MeshId, MeshRevision),
        build: impl FnOnce() -> Option<MeshTree>,
    ) {
        let handle = self.retained.meshes.find(&id);
        let held = handle.and_then(|h| {
            let mut scenes = self.retained.scenes_by_id();
            scenes.find_map(|(scene, rs)| {
                let kept = rs.rays.lends(h, revision)?;
                let _lease = kept.lease.clone();
                Some(Ready::Held { scene, _lease })
            })
        });
        if let Some(ready) = held.or_else(|| build().map(Ready::Built)) {
            let trees = &mut self.retained.ray_meshes.trees;
            trees.insert((id, revision), ready);
        }
    }

    pub(super) fn take_ready(
        &self,
        ready: &mut Prebuilt,
        (mesh, revision): (MeshHandle, MeshRevision),
    ) -> Option<Kept> {
        let id = self.retained.meshes.id(mesh).clone();
        match ready.trees.remove(&(id, revision))? {
            Ready::Built(tree) => Some(Kept::new(revision, tree.extent(), Where::Tree(tree))),
            Ready::Held { scene, .. } if self.ray_path() == Path::Hardware => {
                let lent = self.retained.scene(scene)?.rays.lends(mesh, revision)?;
                Some(Kept::new(
                    revision,
                    lent.extent.clone(),
                    Where::Copy(Some(scene)),
                ))
            }
            Ready::Held { .. } => None,
        }
    }
}

impl RayTree {
    fn lends(&self, mesh: MeshHandle, revision: MeshRevision) -> Option<&Kept> {
        let kept = self.meshes.get(&mesh)?;
        let held = self.path() == Some(Path::Hardware) && kept.is_placed();
        (held && kept.revision == revision).then_some(kept)
    }

    /// Unless a warm-up counts on it; whether any was, or was edited.
    pub(super) fn drop_released(&mut self, resident: Resident) -> bool {
        let gone = |(&h, k): (&MeshHandle, &Kept)| {
            let gone = match resident(h) {
                Some(revision) => revision != k.revision,
                None => Arc::strong_count(&k.lease) == 1,
            };
            gone.then_some(h)
        };
        let gone: Vec<MeshHandle> = self.meshes.iter().filter_map(gone).collect();
        for &mesh in &gone {
            self.meshes.remove(&mesh);
            if let Some(gpu) = &mut self.gpu {
                gpu.leave(mesh);
            }
        }
        !gone.is_empty()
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
        if let Some(kept) = ahead(mesh, revision) {
            slot.insert(kept);
            return Some(false);
        }
        let tree = source_tree((id, mesh, shapes), scene)?;
        slot.insert(Kept::new(revision, tree.extent(), Where::Tree(tree)));
        Some(true)
    }
}

#[cfg(test)]
mod gpu_tests;
#[cfg(test)]
mod moving_gpu_tests;
