//! A frame's hold on the tree ([`RayTree::take`]).

use super::Taken;
use crate::Renderer;
use rusty_scene::{Scene, SceneId};

#[cfg(test)]
pub(crate) fn limit_for_tests(bytes: Option<u64>) {
    super::LIMIT.set(bytes);
}

impl Renderer {
    /// Held as taken until released; `None` when refused or not yet extracted. With
    /// `moving`, the group walks the top of the moving objects on those layers too (the
    /// tracing camera's culling mask), and otherwise empties it.
    pub(crate) fn take_rays(&mut self, scene: &Scene, moving: Option<u32>) -> Option<Taken> {
        let id = scene.id();
        let before = self.retained.scene(id)?.rays.generation();
        self.refresh_rays(id, scene)?;
        self.refresh_moving(id, scene, moving)?;
        if !self.compact_rays(id)? {
            self.refresh_rays(id, scene)?;
            self.refresh_moving(id, scene, moving)?;
        }
        if self.retained.scene(id)?.rays.generation() != before {
            self.retained.ray_meshes.settle();
        }
        let tree = &mut self.retained.scene_mut(id)?.rays;
        tree.take(id, moving.is_some())
    }

    fn compact_rays(&mut self, id: SceneId) -> Option<bool> {
        let mut tree = std::mem::take(&mut self.retained.scene_mut(id)?.rays);
        let stepped = tree.compact(self.ray_gpu());
        self.retained.scene_mut(id)?.rays = tree;
        Some(stepped)
    }

    pub(crate) fn release_rays(&mut self) {
        for rs in self.retained.scenes_mut() {
            rs.rays.release();
        }
    }
}
