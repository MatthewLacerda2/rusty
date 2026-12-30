use super::tests::{baked, options};
use super::*;

const NOON: &str = "2026-06-21T12:00:00Z";

#[test]
fn a_radiance_file_written_in_bands_is_the_one_written_whole() {
    let size = Size::new(40, 150);
    let texel = |x: u32, y: u32| {
        [
            x as f32 * 0.3,
            y as f32 * 90.0,
            if x < 20 { 2.0 } else { 0.1 },
        ]
    };
    let dir = rusty_test_support::temp::dir();
    let [banded, whole] = ["banded.hdr", "whole.hdr"].map(|name| dir.join(name));
    let (format, path) = Format::of(banded.to_str().unwrap()).unwrap();
    let row = |y, out: &mut [Rgba]| {
        for (x, out) in out.iter_mut().enumerate() {
            let [r, g, b] = texel(x as u32, y);
            *out = [r, g, b, 1.0];
        }
    };
    format.write(&path, size, row).unwrap();
    let image = image::Rgb32FImage::from_fn(40, 150, |x, y| image::Rgb(texel(x, y)));
    image.save(&whole).unwrap();
    let read = |path| image::open(path).unwrap().to_rgb32f();
    assert_eq!(read(&banded), read(&whole));
    assert!(!dir.join("banded.hdr.part").exists());
}

#[test]
fn only_a_png_stops_at_white() {
    let [hdr, exr, png, none] = ["a.hdr", "a.EXR", "a.png", "bare"].map(|name| {
        let (sky, image) = baked(options(NOON, 1024), name);
        assert!(name != "bare" || sky.path.ends_with("bare.hdr"));
        image
    });
    let most = |image: &image::Rgb32FImage| image.iter().copied().fold(0.0, f32::max);
    assert!(most(&hdr) > 10_000.0 && most(&exr) > 10_000.0);
    assert_eq!((most(&png), hdr == none), (1.0, true));
    // Away from the sun the three hold one sky, the PNG in sRGB.
    let [h, e, p] = [&hdr, &exr, &png].map(|image| image.get_pixel(700, 200).0[2]);
    assert!((h / e - 1.0).abs() < 0.01, "{h} for {e}");
    let coded = rusty_core::color::linear_to_srgb(e);
    assert!((p - coded).abs() < 0.005, "{p} for {coded}");
}

#[test]
fn two_bakes_are_the_same_bytes_on_any_number_of_threads() {
    let bytes = |bands, name| {
        let bake = || baked(options(NOON, 256), name).0.path;
        std::fs::read(crate::with_bands(bands, bake)).unwrap()
    };
    let one = bytes(1, "one.hdr");
    assert!(one == bytes(3, "three.hdr") && one == bytes(64, "many.hdr"));
}

#[test]
fn an_ending_it_cannot_write_is_refused_and_a_failed_write_leaves_nothing() {
    for path in ["sky.jpg", "sky.v2", "skies/", ""] {
        assert!(Format::of(path).is_err(), "{path:?}");
    }
    let missing = rusty_test_support::temp::dir().join("no_such_folder/sky.hdr");
    let bake = SkyBake::new(options(NOON, 16), missing.to_str().unwrap()).unwrap();
    assert!(bake.write().unwrap_err().contains("cannot write"));
    let folder = rusty_test_support::temp::dir().join("taken.hdr");
    std::fs::create_dir_all(folder.join("inside")).unwrap();
    let bake = SkyBake::new(options(NOON, 16), folder.to_str().unwrap()).unwrap();
    assert!(bake.write().is_err());
    assert!(!folder.with_extension("hdr.part").exists());
}
