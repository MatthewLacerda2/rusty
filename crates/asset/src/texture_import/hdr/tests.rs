//! `.hdr` and both kinds of `.exr`, from the file to its BC6H levels.

use std::path::PathBuf;

use exr::prelude::{f16, write_rgb_file};
use glam::Vec3;
use image::{ColorType, Rgb32FImage};

use crate::lightmap_page::bc6h_rect_texels;
use crate::sidecar::set_texture;
use crate::texture_import::*;

pub(super) const FILES: [&str; 3] = ["sky.hdr", "sky_full.exr", "sky_half.exr"];

/// `image` in the format its name says, a `_half` one in half floats.
pub(super) fn save(dir: &Path, name: &str, image: &Rgb32FImage) -> PathBuf {
    let path = dir.join(name);
    let (w, h) = (image.width() as usize, image.height() as usize);
    let texel = |x: usize, y: usize| image.get_pixel(x as u32, y as u32).0.map(f16::from_f32);
    match name.contains("_half") {
        true => write_rgb_file(&path, w, h, |x, y| texel(x, y).into()).unwrap(),
        false => image.save(&path).unwrap(),
    }
    path
}

/// A dim sky with one texel of sun at (21, 10).
pub(super) fn panorama() -> Rgb32FImage {
    let mut sky = Rgb32FImage::from_fn(64, 32, |_, y| image::Rgb([0.25, 0.5, y as f32 / 32.0]));
    sky.put_pixel(21, 10, image::Rgb([1000.0; 3]));
    sky
}

pub(super) fn blocks(source: &Path) -> Compressed {
    let settings = crate::sidecar::texture(source);
    match load(source, &settings, TextureKind::Colour, true)
        .unwrap()
        .texels
    {
        Texels::Blocks(blocks) => blocks,
        Texels::Image(_) => panic!("{} has no copy", source.display()),
    }
}

pub(super) fn level(made: &Compressed, mip: u32) -> Vec<Vec3> {
    let side = |s: u32| (s >> mip).max(1);
    let size = (side(made.width), side(made.height));
    bc6h_rect_texels(size, &made.levels[mip as usize])
}

fn mean(texels: &[Vec3]) -> Vec3 {
    texels.iter().sum::<Vec3>() / texels.len() as f32
}

#[test]
fn a_texel_at_1000_keeps_its_value_from_every_float_format() {
    let dir = rusty_test_support::temp::dir();
    for name in FILES {
        let file = save(&dir, name, &panorama());
        assert_eq!(refresh(&file, ""), Ok(true), "{name}");
        let made = blocks(&file);
        assert_eq!((made.format, made.levels.len()), (BlockFormat::Bc6h, 7));
        let top = level(&made, 0);
        let sun = top[10 * 64 + 21];
        assert!((sun - 1000.0).abs().max_element() < 20.0, "{name}: {sun}");
        let sky = top[2 * 64 + 40];
        assert!(
            (sky - Vec3::new(0.25, 0.5, 0.0625)).abs().max_element() < 0.02,
            "{name}: {sky}"
        );
        let (whole, last) = (mean(&top), level(&made, 6)[0]);
        // The chain's triangle filter weights a texel by its place: a sixth more here.
        assert!(
            (last / whole - 1.0).abs().max_element() < 0.2,
            "{name}: {last} of {whole}"
        );
    }
}

#[test]
fn near_black_radiance_is_not_lost() {
    let dir = rusty_test_support::temp::dir();
    // Under 2^-14, the smallest normal half float.
    for (name, v) in [
        ("dark_full.exr", 2e-5),
        ("dark_half.exr", 5e-5),
        ("dark.hdr", 3e-5),
    ] {
        let file = save(
            &dir,
            name,
            &Rgb32FImage::from_pixel(8, 8, image::Rgb([v; 3])),
        );
        refresh(&file, "").unwrap();
        for mip in 0..4 {
            let dark = level(&blocks(&file), mip)[0];
            assert!(
                (dark / v - 1.0).abs().max_element() < 0.05,
                "{name} mip {mip}: {dark}"
            );
        }
    }
}

#[test]
fn a_downscale_keeps_radiance_above_one() {
    let dir = rusty_test_support::temp::dir();
    let bright = Rgb32FImage::from_pixel(64, 32, image::Rgb([40.0, 8.0, 0.5]));
    let file = save(&dir, "big.hdr", &bright);
    let settings = TextureSettings {
        max_size: 32,
        ..Default::default()
    };
    set_texture(&file, settings).unwrap();
    let raw = load(&file, &settings, TextureKind::Colour, false).unwrap();
    let Texels::Image(raw) = raw.texels else {
        panic!("asked uncompressed")
    };
    assert_eq!(
        (raw.width(), raw.height(), raw.color()),
        (32, 16, ColorType::Rgb32F)
    );
    assert_eq!(raw.to_rgb32f().get_pixel(5, 5).0, [40.0, 8.0, 0.5]);
    refresh(&file, "").unwrap();
    let texel = level(&blocks(&file), 0)[0];
    assert!(
        (texel - Vec3::new(40.0, 8.0, 0.5)).abs().max_element() < 1.0,
        "{texel}"
    );
}
