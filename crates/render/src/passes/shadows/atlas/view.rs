//! What a frame's plan is made for.

use glam::{Mat4, Vec3};

use super::fit::AtlasSize;
use crate::clusters::LocalLight;

#[derive(Clone, Copy)]
pub(crate) struct Frame<'a> {
    pub lights: &'a [(LocalLight, bool)],
    pub ids: &'a [u32],
    pub view_proj: Mat4,
    pub eye: Vec3,
    /// The atlas's.
    pub size: AtlasSize,
    pub reach: Reach,
}

impl Frame<'_> {
    /// As the shaders' fade measures it.
    pub(super) fn distance(&self, light: &LocalLight) -> f32 {
        self.eye.distance(light.sphere().0)
    }
}

/// Metres from the eye to a light.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Reach {
    /// Past it a light gets no tile.
    pub draws: f32,
    /// Past it a light gives back the tiles it kept.
    pub keeps: f32,
}

impl Reach {
    #[cfg(test)]
    pub(crate) const ENDLESS: Self = Self {
        draws: f32::INFINITY,
        keeps: f32::INFINITY,
    };

    /// A tenth more is kept, so a light at the edge is not baked again at each crossing.
    pub(crate) fn of(distance: f32) -> Self {
        Self {
            draws: distance,
            keeps: distance * 1.1,
        }
    }
}
