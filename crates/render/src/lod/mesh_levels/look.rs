use crate::MaterialData;

/// The roughness at which a reflection is too blurred for a turned normal to show in it.
const BLURRED: f32 = 0.2;

/// An object's largest scale, and its gloss.
pub(crate) type Look = (f32, f32);

/// 1 for a mirror, 0 from [`BLURRED`] up, by the least rough of `records`.
pub(crate) fn gloss<'a>(records: impl Iterator<Item = &'a MaterialData>) -> f32 {
    let sharp = |r: &MaterialData| 1.0 - r.roughness / BLURRED;
    records.map(sharp).fold(0.0, f32::max)
}
