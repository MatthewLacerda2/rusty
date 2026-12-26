//! The *Depth Collision* module: how a `Gpu` emitter's `collision` response meets what the
//! camera sees. A `Cpu` emitter collides with the physics world and reads none of it.

use serde::{Deserialize, Serialize};

rusty_core::named_enum! {
    /// What a `Gpu` emitter's collision response meets. A `Cpu` one reads none of it.
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub enum CollisionSource {
        /// The opaque depth the screen's base camera drew last frame.
        #[default]
        Depth = "Depth",
        /// The scene's static opaque geometry, seen or not, through the ray tree.
        Static = "Static",
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DepthCollision {
    /// How far behind a seen surface, in units, a step may end and still hit it.
    pub thickness: f32,
}

impl Default for DepthCollision {
    fn default() -> Self {
        Self { thickness: 0.5 }
    }
}
