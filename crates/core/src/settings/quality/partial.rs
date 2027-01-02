use serde::de::{DeserializeOwned, Error};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

use super::{
    seeds, Levels, RealtimeReflectionProbes, RefractionQuality, ShadowQuality, Span, SsaoQuality,
    SsilQuality, SsrQuality, SurfaceCacheQuality, TextureStreaming, VolumetricFogQuality,
};

/// Write `patch` over `base` key by key, `path` naming where for a refusal. A key
/// `base` doesn't have is refused, so a misspelled value never loads silently.
pub(super) fn merge(base: &mut Value, patch: &Value, path: &str) -> Result<(), String> {
    let (Value::Object(base), Value::Object(patch)) = (&mut *base, patch) else {
        *base = patch.clone();
        return Ok(());
    };
    for (key, value) in patch {
        let at = format!("{path}{key}");
        let slot = base
            .get_mut(key)
            .ok_or_else(|| format!("a quality preset has no '{at}'"))?;
        merge(slot, value, &format!("{at}."))?;
    }
    Ok(())
}

fn over<'de, D, T>(d: D, base: T, path: &str) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Serialize + DeserializeOwned,
{
    over_checked(d, base, path, |_| Ok(()))
}

fn over_checked<'de, D, T>(
    d: D,
    base: T,
    path: &str,
    check: fn(&Value) -> Result<(), String>,
) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Serialize + DeserializeOwned,
{
    let patch = Value::deserialize(d)?;
    let mut merged = serde_json::to_value(base).map_err(D::Error::custom)?;
    merge(&mut merged, &patch, path).map_err(D::Error::custom)?;
    check(&merged).map_err(D::Error::custom)?;
    serde_json::from_value(merged).map_err(D::Error::custom)
}

pub(super) fn ssao<'de, D: Deserializer<'de>>(d: D) -> Result<Levels<SsaoQuality>, D::Error> {
    over(d, seeds::medium().ssao, "ssao.")
}

pub(super) fn ssil<'de, D: Deserializer<'de>>(d: D) -> Result<Levels<SsilQuality>, D::Error> {
    over(d, seeds::medium().ssil, "ssil.")
}

pub(super) fn surface_cache<'de, D: Deserializer<'de>>(
    d: D,
) -> Result<Levels<SurfaceCacheQuality>, D::Error> {
    let check = |levels: &Value| {
        let mut levels = levels.as_object().into_iter().flatten();
        levels.try_for_each(|(level, written)| {
            SurfaceCacheQuality::check(written).map_err(|e| format!("surface_cache.{level}.{e}"))
        })
    };
    let base = seeds::medium().surface_cache;
    over_checked(d, base, "surface_cache.", check)
}

pub(super) fn ray_traced_refraction<'de, D: Deserializer<'de>>(
    d: D,
) -> Result<RefractionQuality, D::Error> {
    let check = |written: &Value| {
        RefractionQuality::check(written).map_err(|e| format!("ray_traced_refraction.{e}"))
    };
    let base = seeds::medium().ray_traced_refraction;
    over_checked(d, base, "ray_traced_refraction.", check)
}

pub(super) fn ssr<'de, D: Deserializer<'de>>(d: D) -> Result<Levels<SsrQuality>, D::Error> {
    over(d, seeds::medium().ssr, "ssr.")
}

pub(super) fn bloom<'de, D: Deserializer<'de>>(d: D) -> Result<Levels<u32>, D::Error> {
    let base = seeds::medium().bloom_resolution_divisor;
    over(d, base, "bloom_resolution_divisor.")
}

pub(super) fn depth_of_field<'de, D: Deserializer<'de>>(d: D) -> Result<Levels<u32>, D::Error> {
    let base = seeds::medium().depth_of_field_resolution_divisor;
    over(d, base, "depth_of_field_resolution_divisor.")
}

pub(super) fn motion_blur<'de, D: Deserializer<'de>>(d: D) -> Result<Levels<u32>, D::Error> {
    let base = seeds::medium().motion_blur_samples;
    over(d, base, "motion_blur_samples.")
}

pub(super) fn volumetric_fog<'de, D: Deserializer<'de>>(
    d: D,
) -> Result<Levels<VolumetricFogQuality>, D::Error> {
    over(d, seeds::medium().volumetric_fog, "volumetric_fog.")
}

pub(super) fn texture_streaming<'de, D: Deserializer<'de>>(
    d: D,
) -> Result<TextureStreaming, D::Error> {
    over(d, seeds::medium().texture_streaming, "texture_streaming.")
}

pub(super) fn shadows<'de, D: Deserializer<'de>>(d: D) -> Result<ShadowQuality, D::Error> {
    let check = |written: &Value| ShadowQuality::check(written).map_err(|e| format!("shadows.{e}"));
    over_checked(d, seeds::medium().shadows, "shadows.", check)
}

pub(super) fn realtime_reflection_probes<'de, D: Deserializer<'de>>(
    d: D,
) -> Result<RealtimeReflectionProbes, D::Error> {
    let base = seeds::medium().realtime_reflection_probes;
    over(d, base, "realtime_reflection_probes.")
}

const MESH_LOD_THRESHOLD: Span = Span::number("mesh_lod_threshold", 0.0, 64.0);

pub(super) fn mesh_lod_threshold<'de, D: Deserializer<'de>>(d: D) -> Result<f32, D::Error> {
    let pixels = f32::deserialize(d)?;
    let checked = MESH_LOD_THRESHOLD.check(pixels.into());
    checked.map(|()| pixels).map_err(D::Error::custom)
}
