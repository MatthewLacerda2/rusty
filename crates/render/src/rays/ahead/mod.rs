//! Mesh trees built ahead in a load's warm-up.

use std::collections::BTreeMap;
use std::sync::{Arc, Weak};

use super::{Kept, MeshTree, Path};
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
                let kept = rs.rays.lends(h.into(), revision)?;
                let _lease = kept.lease();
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
            Ready::Built(tree) => Some(Kept::built(revision, tree)),
            Ready::Held { scene, .. } if self.ray_path() == Path::Hardware => {
                let rays = &self.retained.scene(scene)?.rays;
                Some(rays.lends(mesh.into(), revision)?.copied(scene))
            }
            Ready::Held { .. } => None,
        }
    }
}

#[cfg(test)]
mod gpu_tests;
#[cfg(test)]
mod moving_gpu_tests;
