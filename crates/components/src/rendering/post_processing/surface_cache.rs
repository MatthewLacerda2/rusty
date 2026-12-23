//! Unity 6.7's Surface Cache Global Illumination: diffuse light that bounces with no bake, kept
//! on patches of the surfaces the camera sees. Off by default.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SurfaceCache {
    pub active: bool,
    /// `0..=4`: `1` is the light as it is kept, above it exaggerated.
    pub intensity: f32,
}

impl SurfaceCache {
    pub const MAX_INTENSITY: f32 = 4.0;
}

impl Default for SurfaceCache {
    fn default() -> Self {
        Self {
            active: false,
            intensity: 1.0,
        }
    }
}
