//! Unity 6.7's Surface Cache Global Illumination: diffuse light that bounces with no bake, kept
//! on patches of the surfaces the camera sees. Off by default.

use serde::{Deserialize, Serialize};

use rusty_core::settings::quality::{EffectQuality, SurfaceCacheQuality};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SurfaceCache {
    pub active: bool,
    /// `0..=4`: `1` is the light as it is kept, above it exaggerated.
    pub intensity: f32,
    pub quality: EffectQuality,
    pub patch_size: f32,
    pub rings: u32,
    pub rays: u32,
    pub resolution_divisor: u32,
}

impl SurfaceCache {
    pub const MAX_INTENSITY: f32 = 4.0;

    pub fn custom(&self) -> SurfaceCacheQuality {
        SurfaceCacheQuality {
            patch_size: self.patch_size,
            rings: self.rings,
            rays: self.rays,
            resolution_divisor: self.resolution_divisor,
        }
    }
}

impl Default for SurfaceCache {
    /// The preset's `Medium` level, where `Custom` starts too.
    fn default() -> Self {
        let SurfaceCacheQuality {
            patch_size,
            rings,
            rays,
            resolution_divisor,
        } = SurfaceCacheQuality::default();
        Self {
            active: false,
            intensity: 1.0,
            quality: EffectQuality::Medium,
            patch_size,
            rings,
            rays,
            resolution_divisor,
        }
    }
}
