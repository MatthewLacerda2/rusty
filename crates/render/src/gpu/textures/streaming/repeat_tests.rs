use super::{Repeat, Worn};
use crate::draw::map_slots::Map;
use crate::draw::uniforms::material_data;
use crate::MaterialData;
use rusty_components::{DetailLayer, MaterialAsset, UvMapping};

/// A metre covers a tenth of the view, a turn of UV0 2 m by 1 m, and the object is 20 m.
const WORN: Worn = Worn {
    metre: 0.1,
    uv: [0.2, 0.1],
    whole: 2.0,
};

fn record(tiling: [f32; 2], edit: impl FnOnce(&mut MaterialAsset)) -> MaterialData {
    let mut m = MaterialAsset {
        tiling,
        ..Default::default()
    };
    edit(&mut m);
    material_data(true, Some(&m))
}

fn of(m: &MaterialData, map: Map) -> f32 {
    Repeat::of(m, &WORN, true).of_slot(map as usize, (1024, 1024))
}

fn near(got: f32, want: f32) {
    assert!((got - want).abs() <= want.abs() * 1e-4, "{got}, not {want}");
}

#[test]
fn a_tiled_map_needs_what_one_repeat_covers_and_an_untiled_one_a_turn_of_the_uvs() {
    let albedo = |tiling| of(&record(tiling, |_| ()), Map::Albedo);
    near(albedo([1.0, 1.0]), 0.2f32.hypot(0.1));
    near(albedo([5.0, 5.0]), 0.2f32.hypot(0.1) / 5.0);
    near(albedo([-4.0, 1.0]), 0.05f32.hypot(0.1));
    assert_eq!(albedo([0.0, 1.0]), f32::INFINITY, "one line of texels");
}

#[test]
fn a_map_longer_one_way_needs_what_its_sharper_axis_does() {
    let m = record([1.0, 1.0], |_| ());
    let wide = Repeat::of(&m, &WORN, true).of_slot(0, (2048, 512));
    // Its 512 texels along v cover 0.1: at that density 2048 cover 0.4.
    near(wide, 0.2f32.hypot(0.4));
}

#[test]
fn a_projected_map_follows_its_world_size_and_never_the_mesh() {
    let mapped = |uv_mapping, world_size, blend_sharpness| {
        let edit = |m: &mut MaterialAsset| {
            (m.uv_mapping, m.world_size) = (uv_mapping, world_size);
            m.blend_sharpness = blend_sharpness;
        };
        of(&record([1.0, 1.0], edit), Map::Albedo)
    };
    let both = 2f32.sqrt();
    let flat = 0.1 * both;
    let four = mapped(UvMapping::Triplanar, 4.0, 4.0);
    near(mapped(UvMapping::Triplanar, 2.0, 4.0), four / 2.0);
    // At sharpness 4 a projection still shows where the normal's share is 64^-¼ of the others'.
    let least = 64f32.powf(-0.25);
    near(four, 4.0 * flat * (2.0 + least * least).sqrt() / least);
    assert!(mapped(UvMapping::Triplanar, 4.0, 64.0) < four * 0.5);
    near(mapped(UvMapping::Triplanar, 4.0, 1.0), 4.0 * flat * 16.0);
    near(mapped(UvMapping::Planar, 4.0, 64.0), 4.0 * flat * 16.0);
}

#[test]
fn a_detail_map_is_judged_by_its_own_tiling_over_the_materials() {
    let layer = DetailLayer {
        map: Some("d.png".into()),
        tiling: [0.25, 0.25],
        ..Default::default()
    };
    let m = record([5.0, 5.0], |m| m.detail = Some(layer));
    near(of(&m, Map::Detail), of(&m, Map::Albedo) * 4.0);
    near(of(&m, Map::DetailMask), of(&m, Map::Albedo));
}

#[test]
fn a_games_shader_keeps_what_one_repeat_over_the_whole_object_needs() {
    let m = record([5.0, 5.0], |_| ());
    let own = Repeat::of(&m, &WORN, false);
    near(own.of_slot(0, (64, 64)), 2.0 * 2f32.sqrt());
    near(own.of_slot(99, (64, 64)), 2.0 * 2f32.sqrt());
}

#[test]
fn two_wearers_of_one_map_take_the_sharper_need() {
    let [near_one, far] = [[2.0, 8.0], [8.0, 2.0]].map(|t| record(t, |_| ()));
    let mut both = Repeat::of(&near_one, &WORN, true);
    both.widen(Repeat::of(&far, &WORN, true));
    near(both.of_slot(0, (8, 8)), 0.1f32.hypot(0.05));
}
