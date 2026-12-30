//! A bake to a float file (`.hdr`, `.exr`) holds the graph's values as radiance.

use super::*;

/// One bake of `texel` to `name`, read back.
fn baked(name: &str, texel: [f32; 4], slot: Slot) -> [f32; 3] {
    let path = rusty_test_support::temp::dir().join(name);
    bake_to_png(&Image::filled(2, texel), slot, path.to_str().unwrap()).unwrap();
    let back = image::open(&path).unwrap();
    assert_eq!(back.color(), image::ColorType::Rgb32F, "{name}");
    back.to_rgb32f().get_pixel(1, 1).0
}

/// RGBE holds eight bits against the largest channel.
fn near(got: [f32; 3], want: [f32; 3]) {
    let step = want[0].max(want[1]).max(want[2]) / 128.0;
    let close = got.iter().zip(want).all(|(g, w)| (g - w).abs() <= step);
    assert!(close, "{got:?}, not {want:?}");
}

#[test]
fn a_float_bake_is_neither_clamped_at_one_nor_encoded() {
    for name in ["sun.hdr", "sun.exr", "upper.HDR", "upper.EXR"] {
        let texel = [20000.0, 500.0, 200.0, 1.0];
        near(baked(name, texel, Slot::BaseColor), [20000.0, 500.0, 200.0]);
        let half = baked(name, [0.5, 0.25, 2.0, 1.0], Slot::BaseColor);
        near(half, [0.5, 0.25, 2.0]);
    }
}

#[test]
fn a_float_bake_writes_nothing_an_import_would_change() {
    for name in ["bad.hdr", "bad.exr"] {
        let texel = [-3.0, f32::NAN, 1.0, 1.0];
        near(baked(name, texel, Slot::Data), [0.0, 0.0, 1.0]);
        let huge = baked(name, [f32::INFINITY, 1e9, 70000.0, 1.0], Slot::Data);
        assert!(huge.iter().all(|&c| c <= 65504.0), "{name}: {huge:?}");
        near(huge, [65504.0; 3]);
    }
}

#[test]
fn a_float_bake_packs_the_channels_its_slot_does() {
    let texel = [2.0, 3.0, 4.0, 1.0];
    let orm = baked("orm.exr", texel, Slot::MetallicRoughness);
    assert_eq!(orm, [0.0, 3.0, 2.0]);
    assert_eq!(baked("height.exr", texel, Slot::Height), [2.0; 3]);
    assert_eq!(baked("level.exr", texel, Slot::Specular), [2.0; 3]);
}
