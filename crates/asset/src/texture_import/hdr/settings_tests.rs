//! What a float file's settings make of it, and a damaged one.

use image::Rgb32FImage;

use super::tests::{blocks, level, panorama, save, FILES};
use crate::sidecar::set_texture;
use crate::texture_import::*;

#[test]
fn a_float_file_takes_its_types_format_and_a_colour_ignores_srgb() {
    let dir = rusty_test_support::temp::dir();
    let file = save(&dir, "typed.exr", &panorama());
    let default = TextureSettings::default();
    let linear = TextureSettings {
        srgb: false,
        ..default
    };
    let single = TextureSettings {
        texture_type: TextureType::SingleChannel,
        ..default
    };
    let mut made = Vec::new();
    for (settings, want) in [
        (default, BlockFormat::Bc6h),
        (linear, BlockFormat::Bc6h),
        (single, BlockFormat::Bc4),
    ] {
        set_texture(&file, settings).unwrap();
        assert_eq!(refresh(&file, ""), Ok(true));
        let loaded = load(&file, &settings, TextureKind::Mask, true).unwrap();
        let Texels::Blocks(blocks) = loaded.texels else {
            panic!("{settings:?}")
        };
        assert_eq!(blocks.format, want);
        made.push(blocks.levels);
    }
    assert_eq!(made[0], made[1], "sRGB changes nothing");
    let normal = TextureSettings {
        texture_type: TextureType::NormalMap,
        ..default
    };
    assert!(is_deep_normal(&file, &normal), "kept as half floats");
    let off = TextureSettings {
        compression: Compression::None,
        ..default
    };
    set_texture(&file, off).unwrap();
    assert_eq!(refresh(&file, ""), Ok(false));
}

#[test]
fn an_8_bit_reader_gets_a_colours_srgb_curve_and_datas_raw_values() {
    let half = Rgb32FImage::from_pixel(1, 1, image::Rgb([0.5, 0.0, 7.0]));
    let half = image::DynamicImage::ImageRgb32F(half);
    assert_eq!(
        to_rgba8(&half, TextureKind::Colour).into_raw(),
        [188, 0, 255, 255]
    );
    assert_eq!(
        to_rgba8(&half, TextureKind::Data).into_raw(),
        [128, 0, 255, 255]
    );
}

#[test]
fn a_float_colour_map_is_made_small_linear() {
    let dir = rusty_test_support::temp::dir();
    let grey = Rgb32FImage::from_pixel(8, 8, image::Rgb([0.5; 3]));
    let file = save(&dir, "ground.exr", &grey);
    for cached in [false, true] {
        assert_eq!(refresh(&file, "") == Ok(true), !cached);
        let mean = thumb(&file, &TextureSettings::default()).unwrap().mean();
        assert!((mean - 0.5).abs().max_element() < 0.01, "{mean}");
    }
}

#[test]
fn a_changed_file_is_imported_again_and_a_deleted_copy_is_made_again() {
    let dir = rusty_test_support::temp::dir();
    let flat = |v: f32| Rgb32FImage::from_pixel(8, 8, image::Rgb([v; 3]));
    for name in FILES {
        let file = save(&dir, name, &flat(3.0));
        refresh(&file, "").unwrap();
        assert_eq!(refresh(&file, ""), Ok(false), "{name}: current");
        save(&dir, name, &flat(9.0));
        rusty_core::fs::written::note_written(&file.to_string_lossy());
        assert_eq!(refresh(&file, ""), Ok(true), "{name}: changed");
        assert!((level(&blocks(&file), 0)[0].x - 9.0).abs() < 0.3, "{name}");
        std::fs::remove_file(cache_file(&file).unwrap()).unwrap();
        assert_eq!(refresh(&file, ""), Ok(true), "{name}: deleted");
    }
}
