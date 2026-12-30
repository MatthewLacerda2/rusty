//! A panorama file for the `Skybox` tests: `scene`'s, and the bakes' and
//! renderer's that read a sky.

/// A panorama for tests: a `top` colour over a `bottom` one (the horizon
/// at the image's middle row), the eastern half's red lifted by `east`, written as
/// a small PNG under the test's own temp dir. Returns its path, as `skybox_path`
/// names it.
pub fn fixture(name: &str, top: [u8; 3], bottom: [u8; 3], east: u8) -> String {
    let (w, h) = (64, 32);
    let image = image::RgbaImage::from_fn(w, h, |x, y| {
        let [r, g, b] = if y < h / 2 { top } else { bottom };
        // u = (atan2(z, x) + π) / 2π: +x (east) is the middle half of the columns.
        let r = if (w / 4..3 * w / 4).contains(&x) {
            r.saturating_add(east)
        } else {
            r
        };
        image::Rgba([r, g, b, 255])
    });
    let path = crate::temp::dir().join(name);
    image.save(&path).expect("write the panorama fixture");
    path.to_string_lossy().into_owned()
}

pub const SPOT_SIZE: (u32, u32) = (64, 32);
/// Under the horizon, toward +Z.
const SPOT: (u32, u32) = (44, 16);

/// Black but for a square of floats; a `side` of 4 fills a BC6H block.
pub fn spot(name: &str, value: f32, side: u32) -> String {
    let (w, h) = SPOT_SIZE;
    let image = image::Rgb32FImage::from_fn(w, h, |x, y| {
        let within = |at: u32, from: u32| (from..from + side).contains(&at);
        let lit = within(x, SPOT.0) && within(y, SPOT.1);
        image::Rgb([if lit { value } else { 0.0 }; 3])
    });
    let path = crate::temp::dir().join(name);
    image.save(&path).expect("write the panorama");
    path.to_string_lossy().into_owned()
}

/// Its middle, unturned.
pub fn spot_dir(side: u32) -> [f32; 3] {
    let turn = std::f32::consts::TAU;
    let middle = side as f32 / 2.0;
    let phi = (SPOT.0 as f32 + middle) / SPOT_SIZE.0 as f32 * turn - turn / 2.0;
    let theta = (SPOT.1 as f32 + middle) / SPOT_SIZE.1 as f32 * turn / 2.0;
    [
        theta.sin() * phi.cos(),
        theta.cos(),
        theta.sin() * phi.sin(),
    ]
}
