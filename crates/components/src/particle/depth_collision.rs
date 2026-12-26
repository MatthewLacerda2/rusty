//! The *Depth Collision* module: how a `Gpu` emitter's `collision` response meets what the
//! camera sees. A `Cpu` emitter collides with the physics world and reads none of it.

use serde::{Deserialize, Serialize};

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
