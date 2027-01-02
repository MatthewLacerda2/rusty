use std::sync::Arc;

use super::MeshLevels;
use rusty_components::MeshComponent;

/// A mesh's levels, and what one object says of them.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ObjectLevels {
    mesh: Arc<MeshLevels>,
    force: Option<usize>,
    pub(super) bias: f32,
}

impl ObjectLevels {
    pub(crate) fn of(mesh: Arc<MeshLevels>, said: &MeshComponent) -> Self {
        Self {
            mesh,
            force: usize::try_from(said.force_mesh_lod).ok(),
            bias: said.mesh_lod_bias,
        }
    }

    pub(super) fn forced(&self) -> Option<usize> {
        self.force.map(|level| level.min(self.count()))
    }
}

impl std::ops::Deref for ObjectLevels {
    type Target = MeshLevels;

    fn deref(&self) -> &MeshLevels {
        &self.mesh
    }
}
