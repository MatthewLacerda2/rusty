//! The *Forces* module. A particle module is its own struct, in its own file or folder, and
//! **one field** on `ParticleEmitterComponent`, so two modules never edit one block.
//! `particles/forces.wgsl` mirrors [`ForceField`]: change them together.

mod field;
mod noise;

pub use field::{ForceField, NOISE_MAX_COORD, NOISE_MAX_OCTAVES, ON_AXIS};

use glam::Vec3;
use serde::{Deserialize, Serialize};

use rusty_core::curve::Curve;

/// Vectors and points are in the emitter's own space.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ParticleForces {
    pub noise: NoiseForce,
    pub force: LifetimeForce,
    pub vortex: VortexForce,
    pub attract: AttractForce,
}

/// Curl noise.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NoiseForce {
    /// An acceleration; 0 is off.
    pub strength: f32,
    /// Cells per unit.
    pub frequency: f32,
    /// Cells per second.
    pub scroll_speed: f32,
    pub octaves: u32,
}

impl Default for NoiseForce {
    fn default() -> Self {
        Self {
            strength: 0.0,
            frequency: 1.0,
            scroll_speed: 0.0,
            octaves: 1,
        }
    }
}

/// `over_life` scales it (empty: 1).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LifetimeForce {
    pub acceleration: Vec3,
    pub over_life: Curve,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct VortexForce {
    /// Right-handed about `axis`.
    pub strength: f32,
    /// Toward the axis.
    pub pull: f32,
    pub axis: Vec3,
}

impl Default for VortexForce {
    fn default() -> Self {
        Self {
            strength: 0.0,
            pull: 0.0,
            axis: Vec3::Y,
        }
    }
}

/// Fades linearly to nothing at `radius` from `point`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AttractForce {
    pub strength: f32,
    pub point: Vec3,
    pub radius: f32,
}

impl Default for AttractForce {
    fn default() -> Self {
        Self {
            strength: 0.0,
            point: Vec3::ZERO,
            radius: 5.0,
        }
    }
}

#[cfg(test)]
mod tests;
