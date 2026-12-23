//! Unity 6.7's Surface Cache Global Illumination: diffuse light that bounces with no bake, kept
//! on patches of the surfaces the camera sees. Off by default.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SurfaceCache {
    pub active: bool,
}
