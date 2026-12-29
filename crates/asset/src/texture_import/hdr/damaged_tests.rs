//! A float file with texels no half float holds, cut short, or with a byte changed.

use image::Rgb32FImage;

use super::tests::{blocks, level, panorama, save, FILES};
use crate::texture_import::*;

#[test]
fn a_texel_no_half_float_holds_is_cleaned() {
    let dir = rusty_test_support::temp::dir();
    let bad = [f32::NAN, -3.0, f32::INFINITY, 1e9, f32::NEG_INFINITY, 2.0];
    let image = Rgb32FImage::from_fn(4, 4, |x, _| {
        image::Rgb([bad[x as usize], bad[x as usize + 2], 1.0])
    });
    let file = save(&dir, "bad.exr", &image);
    let read = decoded(&file).unwrap().into_rgb32f();
    let row: Vec<[f32; 3]> = (0..4).map(|x| read.get_pixel(x, 0).0).collect();
    let most = 65504.0;
    assert_eq!(
        row,
        [
            [0.0, most, 1.0],
            [0.0, most, 1.0],
            [most, 0.0, 1.0],
            [most, 2.0, 1.0]
        ]
    );
    refresh(&file, "").unwrap();
    let made = blocks(&file);
    assert!((0..3)
        .flat_map(|mip| level(&made, mip))
        .all(|t| t.is_finite() && t.min_element() >= 0.0));
}

#[test]
fn a_damaged_float_file_is_named_and_never_a_crash() {
    let dir = rusty_test_support::temp::dir();
    for name in FILES {
        let file = save(&dir, name, &panorama());
        let good = std::fs::read(&file).unwrap();
        for cut in (0..good.len()).step_by(37).chain([good.len() - 1]) {
            std::fs::write(&file, &good[..cut]).unwrap();
            assert!(decoded(&file).is_err(), "{name} cut at {cut}");
        }
        for at in 0..good.len().min(1200) {
            for value in [0, 0x7f, 0xff] {
                let mut bad = good.clone();
                bad[at] = value;
                std::fs::write(&file, bad).unwrap();
                let _ = decoded(&file);
                let _ = imported_size(&file, &TextureSettings::default());
            }
        }
        std::fs::write(&file, &good[..good.len() / 2]).unwrap();
        rusty_core::fs::written::note_written(&file.to_string_lossy());
        let settings = TextureSettings::default();
        assert!(load(&file, &settings, TextureKind::Colour, true).is_none());
    }
    let done = refresh_all(&dir);
    assert_eq!(done.encoded, 0);
    let failed: Vec<_> = (done.failed.iter())
        .map(|(path, _)| path.file_name().unwrap().to_str().unwrap())
        .collect();
    assert_eq!(failed, FILES);
}

#[test]
fn a_float_file_of_no_texels_is_refused() {
    let file = rusty_test_support::temp::dir().join("none.hdr");
    std::fs::write(&file, "#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n\n-Y 0 +X 4\n").unwrap();
    assert!(decoded(&file).is_err());
    assert!(refresh(&file, "").is_err());
}
