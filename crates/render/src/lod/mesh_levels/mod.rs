//! Which generated level of a mesh (Unity's *Mesh LOD*) a camera draws: picked once a frame, where
//! its solids are gathered, so every pass over them draws one level.

mod kept;
mod mesh;

use kept::CameraKey;
pub(crate) use kept::{KeptLevels, ViewLevels};
pub(crate) use mesh::MeshLevels;

use glam::Vec3;

use super::Lens;
use crate::draw::batch::IndexRun;
use rusty_scene::Camera;

/// A coarser level is left only past this many times the threshold that took it.
const SLACK: f32 = 1.25;

#[derive(Clone, Copy, Debug)]
pub(crate) struct LevelEye {
    at: Vec3,
    /// A metre's, 1 m away.
    pixels: f32,
    perspective: bool,
    threshold: f32,
}

impl LevelEye {
    /// `height` and `threshold` in pixels.
    pub(crate) fn new(cam: &Camera, height: u32, threshold: f32) -> Self {
        let lens = Lens::of(cam);
        Self {
            at: cam.position,
            pixels: lens.relative_height(1.0, 1.0) * height as f32,
            perspective: matches!(lens, Lens::Perspective { .. }),
            threshold,
        }
    }

    /// The full mesh inside `bounds`, and where one is no number.
    fn pick(&self, mesh: &MeshLevels, (min, max): (Vec3, Vec3), scale: f32, last: usize) -> usize {
        let away = match self.perspective {
            true => self.at.distance(self.at.clamp(min, max)),
            false => 1.0,
        };
        let metres = self.threshold * away / self.pixels;
        if !(metres > 0.0 && metres.is_finite()) {
            return 0;
        }
        let held = mesh.within(metres * SLACK, scale).min(last);
        mesh.within(metres, scale).max(held)
    }
}

#[derive(Default)]
pub(crate) struct LevelPick {
    /// `None` draws every mesh in full.
    eye: Option<LevelEye>,
    camera: Option<CameraKey>,
    kept: KeptLevels,
    saved: Saved,
}

/// In one pass over the camera's solids.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Saved {
    pub draws: u32,
    pub triangles: u64,
}

impl LevelPick {
    pub(crate) fn new(eye: LevelEye, (camera, kept): (CameraKey, KeptLevels)) -> Self {
        Self {
            eye: Some(eye).filter(|eye| eye.threshold > 0.0),
            camera: Some(camera),
            kept,
            saved: Saved::default(),
        }
    }

    pub(crate) fn saved(&self) -> Saved {
        self.saved
    }

    pub(crate) fn of(
        &mut self,
        (id, slot): (u32, u32),
        mesh: &MeshLevels,
        (bounds, scale): (Option<(Vec3, Vec3)>, f32),
    ) -> usize {
        let Some(eye) = self.eye else {
            return 0;
        };
        let last = self.kept.get(id, slot);
        let level = bounds.map_or(0, |bounds| eye.pick(mesh, bounds, scale, last));
        self.kept.set(id, slot, level);
        level
    }

    pub(crate) fn save(&mut self, full: IndexRun, drawn: IndexRun) {
        if full != drawn {
            self.saved.draws += u32::from(drawn.len() > 0);
            self.saved.triangles += u64::from((full.len().saturating_sub(drawn.len())) / 3);
        }
    }
}

#[cfg(test)]
pub(crate) mod fixture;
#[cfg(test)]
mod gpu_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod walk_gpu_tests;
