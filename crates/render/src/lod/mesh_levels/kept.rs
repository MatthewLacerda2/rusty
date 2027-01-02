use super::{LevelEye, LevelPick};
use crate::draw::camera::CameraCtx;
use crate::RenderView;
use rusty_scene::SceneId;

/// The level each object was last drawn at, which the next pick leans to.
#[derive(Debug, Default)]
pub(crate) struct KeptLevels {
    /// By object slot: the entity it was, and its level. A slot past the end is at 0.
    pub(super) of: Vec<(u32, u8)>,
}

impl KeptLevels {
    pub(super) fn get(&self, id: u32, slot: u32) -> usize {
        let kept = self.of.get(slot as usize);
        // A slot is handed on when its object goes.
        kept.filter(|kept| kept.0 == id)
            .map_or(0, |kept| kept.1.into())
    }

    pub(super) fn set(&mut self, id: u32, slot: u32, level: usize) {
        let at = slot as usize;
        if at >= self.of.len() {
            if level == 0 {
                return;
            }
            self.of.resize(at + 1, (0, 0));
        }
        self.of[at] = (id, level as u8);
    }
}

/// A camera of a view: its scene, its entity (`None` for a free one) and its place in the stack.
pub(crate) type CameraKey = (SceneId, Option<u32>, usize);

/// A view's [`KeptLevels`], one per camera drawn last frame or this one.
#[derive(Debug, Default)]
pub(crate) struct ViewLevels {
    last: Vec<(CameraKey, KeptLevels)>,
    now: Vec<(CameraKey, KeptLevels)>,
}

impl ViewLevels {
    /// Before a frame's first camera: one the last frame did not draw is dropped.
    pub(crate) fn begin(&mut self) {
        self.last = std::mem::take(&mut self.now);
    }

    /// Before [`Self::begin`].
    pub(crate) fn drawn(&self, camera: CameraKey) -> Option<&KeptLevels> {
        let mut drawn = self.now.iter();
        drawn.find(|(key, _)| *key == camera).map(|(_, kept)| kept)
    }

    pub(crate) fn take(&mut self, camera: CameraKey) -> KeptLevels {
        let at = self.last.iter().position(|(key, _)| *key == camera);
        at.map_or_else(KeptLevels::default, |at| self.last.swap_remove(at).1)
    }

    pub(crate) fn keep(&mut self, pick: LevelPick) {
        self.now.extend(pick.camera.map(|of| (of, pick.kept)));
    }
}

impl RenderView {
    /// Every mesh in full in a capture.
    pub(crate) fn pick_levels(&mut self, ctx: &CameraCtx, threshold: f32) -> LevelPick {
        if ctx.stack.output.is_none() {
            return LevelPick::default();
        }
        let at = ctx.uniform.stack[0] as usize;
        if at == 0 {
            self.mesh_levels.begin();
        }
        let camera = (ctx.scene.id(), ctx.stack.entities[at], at);
        let eye = LevelEye::new(ctx.cam, self.scene_size().height, threshold);
        LevelPick::new(eye, (camera, self.mesh_levels.take(camera)))
    }
}
