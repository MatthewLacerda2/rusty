//! A test hook, with its submodules: how a test here, in `dev` or in `shell` gets a GPU
//! (`None`: skip).

use crate::Renderer;

/// Holds a headless budget slot until dropped: never park it in a static.
pub fn headless_or_skip(width: u32, height: u32) -> Option<Renderer> {
    pollster::block_on(Renderer::new_headless(width, height))
}

#[cfg(any(test, feature = "dev"))]
pub use crate::gpu::ops::{plant, sites_of, KeptList, Planted, Site};
#[cfg(any(test, feature = "dev"))]
pub mod culling;
#[cfg(test)]
pub(crate) mod paint;
pub mod pair;
#[cfg(test)]
pub(crate) mod slow;
#[cfg(any(test, feature = "dev"))]
pub mod ssil;
#[cfg(test)]
pub(crate) use paint::{paint, show_paint};
pub use pair::{headless_pair_or_skip, HeadlessPair};

/// The surface cache's light followed for 1 or 2 bounces, or for all with 3, on this thread.
#[cfg(any(test, feature = "dev"))]
pub fn hold_bounces(to: f32) {
    crate::postfx::effects::surface_cache::BOUNCES.set(to);
}

#[cfg(test)]
pub(crate) fn black_sky(scene: &mut rusty_scene::Scene) {
    let path = rusty_test_support::temp::dir().join("black_sky.png");
    image::RgbaImage::from_pixel(2, 1, image::Rgba([0, 0, 0, 255]))
        .save(&path)
        .expect("write the black sky");
    scene.skybox_path = path.to_string_lossy().into_owned();
    scene.flat_ambient();
}

/// An `.exr` holding 50 everywhere.
#[cfg(test)]
pub(crate) fn hdr_map() -> String {
    let img = image::Rgb32FImage::from_pixel(8, 8, image::Rgb([50.0; 3]));
    let path = rusty_test_support::temp::dir().join("rusty_hdr_map.exr");
    img.save(&path).unwrap();
    path.to_string_lossy().into_owned()
}

#[cfg(test)]
pub(crate) use rusty_gpu::test_gpu::run_probe;

#[cfg(test)]
mod tests {
    #[test]
    fn gpu_adapter_present_when_required() {
        let renderer = super::headless_or_skip(4, 4);
        if let Some(r) = &renderer {
            let info = r.device.adapter_info();
            let driver = format!("{} {}", info.driver, info.driver_info);
            eprintln!(
                "[gpu] adapter: {} ({:?}, {driver})",
                info.name, info.backend
            );
        }
        if let Some(name) = rusty_gpu::headless::wanted_adapter() {
            let env = crate::ADAPTER_ENV;
            assert!(
                renderer.is_some(),
                "{env}={name} matches no adapter: fix or unset it"
            );
        }
        if !crate::gpu_required() {
            return;
        }
        assert!(
            renderer.is_some(),
            "{}=1 but no GPU or software adapter was found: on Linux install Mesa's \
             lavapipe (`mesa-vulkan-drivers`), or unset the variable to skip GPU tests",
            crate::REQUIRE_GPU_ENV
        );
    }
}
