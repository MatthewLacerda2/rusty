//! Which generated level of a mesh (Unity's *Mesh LOD*) a camera draws: picked once a frame, where
//! its solids are gathered, so every pass over them draws one level.

mod cast;
mod kept;
mod look;
mod mesh;
mod object;

pub(crate) use cast::CastLevels;
use kept::CameraKey;
pub(crate) use kept::{KeptLevels, ViewLevels};
pub(crate) use look::{gloss, look_of, Look};
pub(crate) use mesh::MeshLevels;
pub(crate) use object::ObjectLevels;

use glam::Vec3;

use super::Lens;
use crate::draw::batch::IndexRun;
use rusty_scene::Camera;

type Aabb = (Vec3, Vec3);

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

    /// In full with no bounds, unless held.
    fn level(
        &self,
        mesh: &ObjectLevels,
        (bounds, look): (Option<Aabb>, Look),
        last: usize,
    ) -> usize {
        let eye = Self {
            threshold: self.threshold * mesh.bias,
            ..*self
        };
        let pick = || bounds.map_or(0, |bounds| eye.pick(mesh, (bounds, look), last));
        mesh.forced().unwrap_or_else(pick)
    }

    /// The full mesh inside `bounds`; a NaN is within nothing, so it draws that too.
    fn pick(&self, mesh: &MeshLevels, of: (Aabb, Look), last: usize) -> usize {
        let ((min, max), look) = of;
        let away = match self.perspective {
            true => self.at.distance(self.at.clamp(min, max)),
            false => 1.0,
        };
        // A reflection moves by twice its mirror's turn, at any distance.
        let pixel = self.threshold / self.pixels;
        let within = |slack: f32| mesh.within((pixel * away * slack, pixel * slack), look);
        within(1.0).max(within(SLACK).min(last))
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
            eye: Some(eye),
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
        mesh: &ObjectLevels,
        at: (Option<Aabb>, Look),
    ) -> usize {
        let Some(eye) = self.eye else {
            return 0;
        };
        let level = eye.level(mesh, at, self.kept.get(id, slot));
        self.kept.set(id, slot, level);
        level
    }

    pub(crate) fn note(&mut self, full: IndexRun, drawn: IndexRun) {
        if full != drawn {
            self.saved.draws += u32::from(drawn.len() > 0);
            self.saved.triangles += u64::from((full.len().saturating_sub(drawn.len())) / 3);
        }
    }
}

#[cfg(test)]
mod cast_tests;
#[cfg(test)]
pub(crate) mod fixture;
#[cfg(test)]
mod frames_gpu_tests;
#[cfg(test)]
mod gpu_tests;
#[cfg(test)]
mod held_gpu_tests;
#[cfg(test)]
mod tests;
