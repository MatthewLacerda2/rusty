use glam::Mat4;

use crate::lod::max_scale;
use crate::scene::{RenderObject, SlotTable};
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

pub(crate) fn look_of(
    object: &RenderObject,
    (palette, records): (&[Mat4], &SlotTable<MaterialData>),
) -> Look {
    // A rig authored in centimetres carries its unit in the pose.
    let posed = palette.iter().copied().map(max_scale).reduce(f32::max);
    let scale = max_scale(object.world) * posed.unwrap_or(1.0);
    let records = object.slots.iter().map(|s| records.get(s.key.record));
    (scale, gloss(records))
}
