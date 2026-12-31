//! A material's numeric ranges, held once: the setters clamp to them, the Inspector's
//! sliders span them, and the renderer holds a scene file's coordinates and detail to them.

use std::ops::RangeInclusive;

use rusty_components::{MaterialAsset, UvMapping};

/// Metallic, roughness, alpha and alpha cutoff.
pub const FACTOR_RANGE: RangeInclusive<f32> = 0.0..=1.0;
pub const NORMAL_SCALE_RANGE: RangeInclusive<f32> = 0.0..=rusty_components::NORMAL_SCALE_MAX;
/// HDRP's range for the albedo, normal and smoothness detail scales.
pub const DETAIL_SCALE_RANGE: RangeInclusive<f32> = 0.0..=2.0;
/// Each lane of `tiling` and `offset`, in repeats.
pub const MAP_COORD_RANGE: RangeInclusive<f32> = -1000.0..=1000.0;
/// Metres one repeat covers under a world mapping.
pub const WORLD_SIZE_RANGE: RangeInclusive<f32> = 0.01..=100.0;
/// The power the normal is raised to before it weights the triplanar projections.
pub const BLEND_SHARPNESS_RANGE: RangeInclusive<f32> = 1.0..=64.0;
/// The height map's depth, as a fraction of one repeat's width.
pub const HEIGHT_SCALE_RANGE: RangeInclusive<f32> = 0.0..=rusty_components::HEIGHT_SCALE_MAX;
/// The height map's march steps, each count: HDRP Lit's `[1, 64]`.
pub const HEIGHT_STEPS_RANGE: RangeInclusive<f32> =
    rusty_components::HEIGHT_STEPS_MIN as f32..=rusty_components::HEIGHT_STEPS_MAX as f32;

fn within(v: f32, r: &RangeInclusive<f32>) -> f32 {
    v.clamp(*r.start(), *r.end())
}

/// Unity's Tiling/Offset, glTF's v.
pub fn uv_st(m: &MaterialAsset) -> [f32; 4] {
    let [sx, sy] = m.tiling.map(|v| within(v, &MAP_COORD_RANGE));
    let [ox, oy] = m.offset.map(|v| within(v, &MAP_COORD_RANGE));
    let oy = match m.uv_mapping {
        UvMapping::Uv0 => 1.0 - sy - oy,
        UvMapping::Planar | UvMapping::Triplanar => oy,
    };
    [sx, sy, ox, oy]
}

pub fn world_scale(m: &MaterialAsset) -> f32 {
    1.0 / within(m.world_size, &WORLD_SIZE_RANGE)
}
