//! `MipLevel` on the wall fixture.

use super::gpu_fixture::{near, shot, wall, RES};
use rusty_asset::MapRef;
use rusty_components::LightComponent;
use rusty_scene::camera::DEFAULT_FOV;
use rusty_scene::create::default_light;
use rusty_scene::Scene;

/// The wall's front face, in metres from the camera.
const DEPTH: f32 = 2.9;
/// The wall's width in metres.
const WIDTH: f32 = 8.0;
/// The map's side, in texels.
pub(super) const MAP: u32 = 16;

pub(super) const LEVEL_0: [u8; 3] = [26, 26, 26];
pub(super) const LEVEL_2: [u8; 3] = [0, 0, 255];
const MAGENTA: [u8; 3] = [255, 0, 255];
const NO_MAP: [u8; 3] = [128, 128, 128];

/// The tiling that reads the map texel to pixel.
pub(super) fn texel_to_pixel() -> f32 {
    let pixels_per_metre = RES as f32 / (2.0 * DEPTH * (DEFAULT_FOV.to_radians() / 2.0).tan());
    pixels_per_metre * WIDTH / MAP as f32
}

/// A square map named apart per test.
pub(super) fn map_png(name: &str, side: u32) -> MapRef {
    let path = rusty_test_support::temp::dir().join(format!("mip_level_{name}.png"));
    image::RgbaImage::from_pixel(side, side, image::Rgba([200, 200, 200, 255]))
        .save(&path)
        .expect("a test image");
    MapRef::new(path.to_string_lossy().into_owned())
}

/// `wall()` with its base colour map set and tiled `tiling` times across the face.
pub(super) fn textured(name: &str, tiling: f32) -> (Scene, u32) {
    let (mut scene, cam) = wall();
    let asset = scene.materials.get_mut("Wall").unwrap();
    asset.base_color_map = Some(map_png(name, MAP));
    asset.tiling = [tiling, tiling];
    (scene, cam)
}

#[test]
fn gpu_mip_level_a_texel_to_pixel_wall_reads_level_zero() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let (mut scene, cam) = textured("one", texel_to_pixel());
    near(
        shot(&mut r, &mut scene, Some(cam), "MipLevel"),
        LEVEL_0,
        "texel to pixel",
    );
}

#[test]
fn gpu_mip_level_four_times_the_tiling_reads_level_two() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let (mut scene, cam) = textured("four", 4.0 * texel_to_pixel());
    near(
        shot(&mut r, &mut scene, Some(cam), "MipLevel"),
        LEVEL_2,
        "four times the tiling",
    );
}

#[test]
fn gpu_mip_level_a_map_stretched_over_the_wall_reads_magenta() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    // An eighth of the tiling is three levels below 0: stretched, too small for its wall.
    let (mut scene, cam) = textured("stretched", texel_to_pixel() / 8.0);
    near(
        shot(&mut r, &mut scene, Some(cam), "MipLevel"),
        MAGENTA,
        "stretched",
    );
}

#[test]
fn gpu_mip_level_no_map_reads_mid_grey_not_level_zero() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let (mut scene, cam) = wall();
    near(
        shot(&mut r, &mut scene, Some(cam), "MipLevel"),
        NO_MAP,
        "no map",
    );
    assert_ne!(NO_MAP, LEVEL_0, "no map must not look like level 0");
    assert_ne!(MAGENTA, LEVEL_0, "stretched must not look like level 0");
}

#[test]
fn gpu_mip_level_an_unlit_surface_shows_its_level() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let (mut scene, cam) = textured("unlit", 4.0 * texel_to_pixel());
    // Unlit: a light's own mesh runs no light loop.
    let wall_id = scene.find_entity_by_name("Wall").unwrap();
    let light = LightComponent {
        cast_shadows: false,
        ..default_light()
    };
    scene.world.set_light(wall_id, Some(light));
    near(
        shot(&mut r, &mut scene, Some(cam), "MipLevel"),
        LEVEL_2,
        "unlit, four times the tiling",
    );
}
