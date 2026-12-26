//! Unity 6.7's Surface Cache Global Illumination: diffuse light that bounces with no bake, kept
//! on patches of the surfaces the camera sees. Off by default.

use serde::{Deserialize, Deserializer, Serialize};

use rusty_core::settings::quality::{EffectQuality, SurfaceCacheQuality};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SurfaceCache {
    pub active: bool,
    /// `0..=4`: `1` is the light as it is kept, above it exaggerated.
    pub intensity: f32,
    pub quality: EffectQuality,
    // Held here, not by the ops as a field's is on load: these refuse.
    #[serde(deserialize_with = "patch_size")]
    pub patch_size: f32,
    #[serde(deserialize_with = "rings")]
    pub rings: u32,
    #[serde(deserialize_with = "rays")]
    pub rays: u32,
    #[serde(deserialize_with = "resolution_divisor")]
    pub resolution_divisor: u32,
}

fn patch_size<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    f32::deserialize(d).map(SurfaceCacheQuality::held_size)
}

fn rings<'de, D: Deserializer<'de>>(d: D) -> Result<u32, D::Error> {
    SurfaceCacheQuality::RINGS.read(d)
}

fn rays<'de, D: Deserializer<'de>>(d: D) -> Result<u32, D::Error> {
    SurfaceCacheQuality::RAYS.read(d)
}

fn resolution_divisor<'de, D: Deserializer<'de>>(d: D) -> Result<u32, D::Error> {
    SurfaceCacheQuality::RESOLUTION_DIVISOR.read(d)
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
