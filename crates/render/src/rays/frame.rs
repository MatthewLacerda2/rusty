//! A frame's hold on the tree: a top-only upload rewrites the nodes a recorded bind group
//! walks, so the frame takes it once before any pass records and keeps it until it ends.

use crate::Renderer;
use rusty_scene::{Scene, SceneId};

#[cfg(test)]
pub(crate) fn limit_for_tests(bytes: Option<u64>) {
    super::gpu::LIMIT.set(bytes);
}

/// A frame's tree: its group, the same one walking no moving object, and the path whose
/// pipelines take them.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Taken {
    pub group: wgpu::BindGroup,
    pub statics: wgpu::BindGroup,
    pub path: super::Path,
}

impl Renderer {
    /// Held as taken until released; `None` when refused or not yet extracted. With
    /// `moving`, the group walks the top of the moving objects on those layers too (the
    /// tracing camera's culling mask), and otherwise empties it.
    pub(crate) fn take_rays(&mut self, scene: &Scene, moving: Option<u32>) -> Option<Taken> {
        let before = self.retained.scene(scene.id())?.rays.generation;
        self.refresh_rays(scene.id(), scene)?;
        self.refresh_moving(scene.id(), scene, moving)?;
        if !self.compact_rays(scene.id())? {
            self.refresh_rays(scene.id(), scene)?;
            self.refresh_moving(scene.id(), scene, moving)?;
        }
        if self.retained.scene(scene.id())?.rays.generation != before {
            self.retained.ray_meshes.settle();
        }
        let tree = &mut self.retained.scene_mut(scene.id())?.rays;
        tree.held = true;
        if tree.refused() {
            if !tree.fallback_said {
                log::warn!(
                    "[Render] SSR's Mixed tracing falls back to RayMarching, the surface cache \
                     stays off, ray-traced refraction keeps to the screen and Static particle \
                     collision falls back to Depth in scene {:?}: \
                     its ray-traced tree does not fit this GPU",
                    scene.id()
                );
                tree.fallback_said = true;
            }
            return None;
        }
        tree.fallback_said = false;
        let group = match moving {
            Some(_) => tree.moving_bind_group(),
            None => tree.bind_group(),
        };
        Some(Taken {
            group: group?.clone(),
            statics: tree.bind_group()?.clone(),
            path: tree.path()?,
        })
    }

    /// `false` when the tree must be refreshed again.
    fn compact_rays(&mut self, id: SceneId) -> Option<bool> {
        let rays = &mut self.retained.scene_mut(id)?.rays;
        if rays.held {
            return Some(true);
        }
        let mut tree = std::mem::take(rays);
        let gpu = (&self.device, &self.queue, &self.retained.ray_support);
        let held = tree.gpu.as_mut();
        let stepped = held.is_none_or(|g| g.compact(gpu).is_some());
        if !stepped {
            tree.start_over();
        }
        self.retained.scene_mut(id)?.rays = tree;
        Some(stepped)
    }

    pub(crate) fn release_rays(&mut self) {
        for rs in self.retained.scenes_mut() {
            rs.rays.held = false;
        }
    }
}
