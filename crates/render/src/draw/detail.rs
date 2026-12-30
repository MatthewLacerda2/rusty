use std::ops::RangeInclusive;

use crate::gpu::uniforms::DetailUniform;
use rusty_components::{MaterialAsset, UvMapping};
use rusty_scene::rules::material::{DETAIL_SCALE_RANGE, MAP_COORD_RANGE, WORLD_SIZE_RANGE};
use rusty_scene::Scene;

/// Metres: a static object nudged within one keeps its marks.
const CELL: f32 = 0.5;
/// Keeps the cells' edges off the round numbers levels are laid out on.
const OFF_GRID: f32 = 0.37;

/// Of where a static object stands in the level, whatever the floating origin's shifts; 0 for one
/// that is not static, whose detail would slide as it moves.
pub(crate) fn place_hash(scene: &Scene, id: u32) -> u64 {
    if !scene.world.is_static(id) {
        return 0;
    }
    let at = scene.authored_placement(lod_group_of(scene, id).unwrap_or(id));
    let cell = (at.w_axis.truncate() / CELL + OFF_GRID).floor().as_ivec3();
    rusty_core::hash::content(bytemuck::bytes_of(&cell.to_array()))
}

/// The group above `id` that lists it: its levels stand for one object.
fn lod_group_of(scene: &Scene, id: u32) -> Option<u32> {
    let mut above = scene.world.self_and_ancestors(id);
    above.find(|&group| {
        let lod = scene.world.lod_group(group);
        lod.is_some_and(|lod| lod.renderers().any(|r| r == id))
    })
}

pub(crate) fn detail_uniform(c: &MaterialAsset) -> DetailUniform {
    let Some(d) = c.detail.as_ref().filter(|d| d.map.is_some()) else {
        return DetailUniform::default();
    };
    let within = |v: f32, r: &RangeInclusive<f32>| v.clamp(*r.start(), *r.end());
    let [sx, sy] = d.tiling.map(|v| within(v, &MAP_COORD_RANGE));
    let [ox, oy] = d.offset.map(|v| within(v, &MAP_COORD_RANGE));
    let oy = match c.uv_mapping {
        UvMapping::Uv0 => 1.0 - sy - oy,
        UvMapping::Planar | UvMapping::Triplanar => oy,
    };
    let scale = |v: f32| within(v, &DETAIL_SCALE_RANGE);
    DetailUniform {
        detail_st: [sx, sy, ox, oy],
        use_detail_map: 1,
        detail_world_scale: 1.0 / within(d.world_size, &WORLD_SIZE_RANGE),
        detail_albedo_scale: scale(d.albedo_scale),
        detail_normal_scale: scale(d.normal_scale),
        detail_smoothness_scale: scale(d.smoothness_scale),
        use_detail_mask: u32::from(d.mask.is_some()),
        detail_shift_per_object: u32::from(d.shift_per_object && c.uv_mapping == UvMapping::Uv0),
        _pad: 0,
    }
}

#[cfg(test)]
#[path = "detail_place_tests.rs"]
mod place_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use rusty_components::DetailLayer;

    fn with(uv_mapping: UvMapping, layer: DetailLayer) -> MaterialAsset {
        MaterialAsset {
            uv_mapping,
            detail: Some(layer),
            ..MaterialAsset::default()
        }
    }

    fn mapped() -> DetailLayer {
        DetailLayer {
            map: Some("d.png".into()),
            tiling: [4.0, 2.0],
            offset: [0.25, 0.1],
            ..DetailLayer::default()
        }
    }

    #[test]
    fn no_layer_or_no_map_is_all_zero() {
        let zero = DetailUniform::default();
        assert_eq!(detail_uniform(&MaterialAsset::default()), zero);
        let mapless = with(UvMapping::Uv0, DetailLayer::default());
        assert_eq!(detail_uniform(&mapless), zero);
    }

    #[test]
    fn uv0_packs_unitys_v_and_a_world_mapping_packs_as_set() {
        let uv0 = detail_uniform(&with(UvMapping::Uv0, mapped()));
        assert_eq!((uv0.use_detail_map, uv0.use_detail_mask), (1, 0));
        assert_eq!(uv0.detail_st, [4.0, 2.0, 0.25, 1.0 - 2.0 - 0.1]);
        let planar = detail_uniform(&with(UvMapping::Planar, mapped()));
        assert_eq!(planar.detail_st, [4.0, 2.0, 0.25, 0.1]);
    }

    #[test]
    fn a_layer_projected_from_the_world_is_never_shifted() {
        let shifted = |uv_mapping, shift_per_object| {
            let layer = DetailLayer {
                shift_per_object,
                ..mapped()
            };
            detail_uniform(&with(uv_mapping, layer)).detail_shift_per_object
        };
        assert_eq!(shifted(UvMapping::Uv0, true), 1);
        assert_eq!(shifted(UvMapping::Uv0, false), 0);
        assert_eq!(shifted(UvMapping::Planar, true), 0);
        assert_eq!(shifted(UvMapping::Triplanar, true), 0);
    }

    #[test]
    fn a_mask_is_flagged_beside_a_map_and_alone_draws_nothing() {
        let masked = DetailLayer {
            mask: Some("m.png".into()),
            ..mapped()
        };
        assert_eq!(
            detail_uniform(&with(UvMapping::Planar, masked)).use_detail_mask,
            1
        );
        let lone = DetailLayer {
            mask: Some("m.png".into()),
            ..DetailLayer::default()
        };
        let off = detail_uniform(&with(UvMapping::Uv0, lone));
        assert_eq!(off, DetailUniform::default());
    }

    #[test]
    fn a_hand_written_layer_is_clamped_to_its_rows_ranges() {
        let wild = DetailLayer {
            world_size: 0.0,
            albedo_scale: f32::INFINITY,
            normal_scale: -1.0,
            smoothness_scale: 3.0,
            ..mapped()
        };
        let u = detail_uniform(&with(UvMapping::Triplanar, wild));
        assert_eq!(u.detail_world_scale, 100.0, "0.01 m at the least");
        let scales = (u.detail_albedo_scale, u.detail_normal_scale);
        assert_eq!((scales, u.detail_smoothness_scale), ((2.0, 0.0), 2.0));
    }
}
