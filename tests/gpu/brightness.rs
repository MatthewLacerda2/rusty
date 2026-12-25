//! How bright a capture is, and a scene with only its own lights to be bright by.

use std::path::Path;

/// The mean of every RGB channel of the PNG at `path`, in `0..=255`.
pub fn mean_brightness(path: &Path) -> f64 {
    mean(&image::open(path).expect("open the capture").to_rgb8())
}

/// The mean of every RGB channel of `img`, in `0..=255`.
pub fn mean(img: &image::RgbImage) -> f64 {
    let sum: u64 = img.pixels().flat_map(|p| p.0).map(u64::from).sum();
    sum as f64 / (img.pixels().len() * 3) as f64
}

/// Give `scene` a black skybox panorama, so only its own lights and emissives light
/// it: `ambient_intensity = 0` leaves the procedural sky lighting every surface.
pub fn black_sky(scene: &mut rusty::scene::Scene) {
    let path = crate::temp::dir().join("black_sky.png");
    image::RgbaImage::from_pixel(2, 1, image::Rgba([0, 0, 0, 255]))
        .save(&path)
        .expect("write the black sky");
    scene.skybox_path = path.to_string_lossy().into_owned();
}
