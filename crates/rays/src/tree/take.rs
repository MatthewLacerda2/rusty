//! A frame's hold on the tree: a top-only upload rewrites the nodes a recorded bind group
//! walks, so the frame takes it once before any pass records and keeps it until it ends.

use crate::{Path, RayGpu, RayTree};
use rusty_scene::SceneId;

/// A frame's tree: its group, the same one walking no moving object, and the path whose
/// pipelines take them.
#[derive(Clone, Debug, PartialEq)]
pub struct Taken {
    pub group: wgpu::BindGroup,
    pub statics: wgpu::BindGroup,
    pub path: Path,
}

impl RayTree {
    /// Held as taken until released; `None` when refused. With `moving`, the group walks the top
    /// of the moving objects too.
    pub fn take(&mut self, scene: SceneId, moving: bool) -> Option<Taken> {
        self.held = true;
        if self.refused() {
            if !self.fallback_said {
                log::warn!(
                    "[Render] SSR's Mixed tracing falls back to RayMarching, the surface cache \
                     stays off, ray-traced refraction keeps to the screen and Static particle \
                     collision falls back to Depth in scene {:?}: \
                     its ray-traced tree does not fit this GPU",
                    scene
                );
                self.fallback_said = true;
            }
            return None;
        }
        self.fallback_said = false;
        let group = match moving {
            true => self.moving_bind_group(),
            false => self.bind_group(),
        };
        Some(Taken {
            group: group?.clone(),
            statics: self.bind_group()?.clone(),
            path: self.path()?,
        })
    }

    /// A step of the structures' compaction; `false` when the tree must be refreshed again.
    pub fn compact(&mut self, gpu: RayGpu) -> bool {
        if self.held {
            return true;
        }
        let held = self.gpu.as_mut();
        let stepped = held.is_none_or(|g| g.compact(gpu.parts()).is_some());
        if !stepped {
            self.start_over();
        }
        stepped
    }

    pub fn is_held(&self) -> bool {
        self.held
    }

    pub fn release(&mut self) {
        self.held = false;
    }
}
