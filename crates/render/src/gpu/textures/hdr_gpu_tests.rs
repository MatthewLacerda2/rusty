//! A float image on the GPU: BC6H from its import, half floats before it.

use std::path::Path;

use super::compressed::FEATURE;
use super::deep::{serves, DEEP_FORMAT, SIGNED_NORMAL_MAP};
use super::freshness_tests::{centre, emissive_scene, temp_png};
use super::TextureKind;
use rusty_asset::sidecar::{set_texture, TextureSettings, TextureType};
use rusty_asset::texture_import::refresh;
use rusty_asset::MapRef;
use rusty_components::MaterialAsset;

const KINDS: [TextureKind; 4] = [
    TextureKind::Colour,
    TextureKind::Data,
    TextureKind::Normal,
    TextureKind::Mask,
];

fn flat(name: &str, texel: [f32; 3]) -> String {
    let path = temp_png(name).replace(".png", ".exr");
    let image = image::Rgb32FImage::from_pixel(16, 16, image::Rgb(texel));
    image.save(&path).unwrap();
    let copy = rusty_asset::texture_import::cache_file(Path::new(&path)).unwrap();
    let _ = std::fs::remove_file(copy);
    path
}

#[test]
fn gpu_a_float_image_serves_every_slot_as_bc6h_and_as_half_floats() {
    let Some(mut renderer) = crate::test_gpu::headless_or_skip(16, 16) else {
        return;
    };
    let raw = flat("hdr_raw", [4.0, 0.5, 0.5]);
    let made = flat("hdr_made", [4.0, 0.5, 0.5]);
    refresh(Path::new(&made), "").unwrap();
    let packed = match renderer.device.features().contains(FEATURE) {
        true => wgpu::TextureFormat::Bc6hRgbUfloat,
        false => DEEP_FORMAT,
    };
    for (path, want) in [(&raw, DEEP_FORMAT), (&made, packed)] {
        let map = MapRef::from(path.as_str());
        let texture = renderer.load_texture(&map);
        assert_eq!(texture.texture.format(), want);
        assert_eq!(texture.texture.mip_level_count(), 5);
        assert!(KINDS.iter().all(|&kind| serves(&texture, kind)), "{path}");
        let material = MaterialAsset {
            normal_map: Some(map),
            ..Default::default()
        };
        let record = crate::draw::uniforms::material_data(true, Some(&material));
        let record = renderer.with_map_channels(record, Some(&material));
        assert_ne!(record.use_normal_map, SIGNED_NORMAL_MAP, "not a signed one");
    }
    let root = Path::new(&raw).parent().unwrap();
    let uncached = renderer.uncached_textures(root).count == 1;
    assert_eq!(uncached, packed != DEEP_FORMAT, "the raw one");
}

#[test]
fn gpu_a_float_normal_map_reaches_its_slot_signed() {
    let Some(mut renderer) = crate::test_gpu::headless_or_skip(16, 16) else {
        return;
    };
    let path = flat("hdr_normal", [0.5, 0.5, 1.0]);
    let normal = TextureSettings {
        texture_type: TextureType::NormalMap,
        ..Default::default()
    };
    set_texture(Path::new(&path), normal).unwrap();
    let map = MapRef::from(path.as_str());
    let texture = renderer.load_texture_as(&map, TextureKind::Normal);
    assert_eq!(texture.texture.format(), DEEP_FORMAT);
    assert!(texture.signed_normal);
}

/// Halved by the factor: 0.25 is sRGB byte 137, and 4, clamped at 1 as in 8 bits, 188. The mask
/// slot comes second, so it reads the colour slot's copy.
#[test]
fn gpu_a_float_data_map_in_a_colour_slot_draws_its_linear_value() {
    let Some(mut renderer) = crate::test_gpu::headless_or_skip(16, 16) else {
        return;
    };
    for texture_type in [TextureType::SingleChannel, TextureType::NormalMap] {
        let name = texture_type.name();
        let path = flat(&format!("hdr_{name}_colour"), [0.5, 0.5, 4.0]);
        let settings = TextureSettings {
            texture_type,
            ..Default::default()
        };
        set_texture(Path::new(&path), settings).unwrap();
        let mut scene = emissive_scene(&path);
        scene.materials.get_mut("glow").unwrap().emissive = [0.5; 3];
        let drawn = centre(&mut renderer, &scene);
        let off = [137u8, 137, 188].iter().zip(&drawn);
        let off = off.map(|(a, b)| a.abs_diff(*b)).max().unwrap();
        assert!(off <= 4, "{name}: {drawn:?}");
        let map = MapRef::from(path.as_str());
        let mask = renderer.load_texture_as(&map, TextureKind::Mask);
        assert_eq!(mask.texture.format(), DEEP_FORMAT, "{name}: no curve");
        assert!(!mask.signed_normal, "{name}");
        let normal = renderer.load_texture_as(&map, TextureKind::Normal);
        let signed = texture_type == TextureType::NormalMap;
        assert_eq!(normal.signed_normal, signed, "{name}");
    }
}

/// The factor scales the map back under 1: a map clamped at 1 would draw eight times darker.
#[test]
fn gpu_an_emissive_map_above_one_draws_at_its_value() {
    let Some(mut renderer) = crate::test_gpu::headless_or_skip(16, 16) else {
        return;
    };
    let raw = flat("hdr_glow_raw", [8.0, 4.0, 0.0]);
    let made = flat("hdr_glow", [8.0, 4.0, 0.0]);
    refresh(Path::new(&made), "").unwrap();
    for path in [raw, made] {
        let mut scene = emissive_scene(&path);
        scene.materials.get_mut("glow").unwrap().emissive = [0.0625; 3];
        let drawn = centre(&mut renderer, &scene);
        // 0.5 and 0.25, linear, in sRGB bytes.
        let off = [188u8, 137, 0]
            .iter()
            .zip(&drawn)
            .map(|(a, b)| a.abs_diff(*b));
        assert!(off.max().unwrap() <= 4, "{path}: {drawn:?}");
    }
}
