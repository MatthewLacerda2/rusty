use rusty_asset::IMAGE_EXTENSIONS;

#[test]
fn every_listed_image_format_round_trips_through_the_decoder() {
    let dir = rusty_test_support::temp::dir().join("image_formats");
    std::fs::create_dir_all(&dir).unwrap();
    let pixels = image::RgbImage::from_pixel(4, 4, image::Rgb([200, 40, 10]));
    let pixels = image::DynamicImage::ImageRgb8(pixels);
    for ext in IMAGE_EXTENSIONS {
        let path = dir.join(format!("swatch.{}", ext.to_uppercase()));
        let format = image::ImageFormat::from_extension(ext).unwrap();
        let float = matches!(*ext, "hdr" | "exr");
        let texels = float.then(|| pixels.to_rgb32f().into());
        (texels.unwrap_or_else(|| pixels.clone()))
            .save_with_format(&path, format)
            .unwrap_or_else(|e| panic!("encode .{ext}: {e}"));
        let decoded = image::open(&path).unwrap_or_else(|e| panic!("decode .{ext}: {e}"));
        assert_eq!((decoded.width(), decoded.height()), (4, 4), "{ext}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
