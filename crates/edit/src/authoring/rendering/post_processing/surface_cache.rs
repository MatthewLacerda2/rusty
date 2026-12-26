use super::{Effect, Knob};
use crate::authoring::fields::table::{Access, Field};
use crate::authoring::fields::value::merged;
use rusty_components::{PostProcessingComponent, SurfaceCache};
use rusty_core::settings::quality::{EffectQuality, SurfaceCacheQuality as Quality};
use rusty_scene::rules::sanitize::clamped;

pub fn set_active(vc: &mut PostProcessingComponent, active: bool) {
    vc.surface_cache.active = active;
}

pub fn set_intensity(vc: &mut PostProcessingComponent, intensity: f32) {
    vc.surface_cache.intensity = clamped(intensity, 0.0, SurfaceCache::MAX_INTENSITY);
}

pub fn set_quality(vc: &mut PostProcessingComponent, quality: EffectQuality) {
    vc.surface_cache.quality = quality;
}

/// Refused out of its range, as the three below: a held value would remake the cache at a size
/// nobody asked for.
// lint: allow(sanitize) `check` refuses a NaN and an infinity too
pub fn set_patch_size(vc: &mut PostProcessingComponent, metres: f64) -> Result<(), String> {
    Quality::PATCH_SIZE.check(metres)?;
    vc.surface_cache.patch_size = metres as f32;
    Ok(())
}

// lint: allow(sanitize) `check` refuses a NaN and an infinity too
pub fn set_rings(vc: &mut PostProcessingComponent, rings: f64) -> Result<(), String> {
    Quality::RINGS.check(rings)?;
    vc.surface_cache.rings = rings as u32;
    Ok(())
}

// lint: allow(sanitize) `check` refuses a NaN and an infinity too
pub fn set_rays(vc: &mut PostProcessingComponent, rays: f64) -> Result<(), String> {
    Quality::RAYS.check(rays)?;
    vc.surface_cache.rays = rays as u32;
    Ok(())
}

// lint: allow(sanitize) `check` refuses a NaN and an infinity too
pub fn set_resolution_divisor(
    vc: &mut PostProcessingComponent,
    divisor: f64,
) -> Result<(), String> {
    Quality::RESOLUTION_DIVISOR.check(divisor)?;
    vc.surface_cache.resolution_divisor = divisor as u32;
    Ok(())
}

fn write(vc: &mut PostProcessingComponent, json: serde_json::Value) -> Result<(), String> {
    // Before a count is read as one, which would refuse a negative without its range.
    Quality::check(&json)?;
    let v: SurfaceCache = merged(&vc.surface_cache, json)?;
    set_active(vc, v.active);
    set_intensity(vc, v.intensity);
    set_quality(vc, v.quality);
    set_patch_size(vc, v.patch_size.into())?;
    set_rings(vc, v.rings.into())?;
    set_rays(vc, v.rays.into())?;
    set_resolution_divisor(vc, v.resolution_divisor.into())
}

pub const EFFECT: Effect = Effect {
    name: "surface_cache",
    field: Field {
        name: "surface_cache",
        access: Access::Merge(write),
        unheld: None,
    },
    knobs: &[Knob {
        field: "intensity",
        api: Some("SurfaceCacheIntensity"),
        get: |vc| vc.surface_cache.intensity,
        set: set_intensity,
    }],
};
