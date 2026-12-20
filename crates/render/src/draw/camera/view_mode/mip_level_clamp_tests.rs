//! `MipLevel`'s clamp to the map's last mip, and the anisotropic rule on a non-square footprint.

use super::gpu_fixture::{near, shot, wall};
use super::mip_level_tests::{map_png, texel_to_pixel, textured, LEVEL_0, LEVEL_2, MAP};
use crate::gpu::textures::TRILINEAR_ANISOTROPY;
use rusty_scene::Scene;

const LEVEL_4: [u8; 3] = [0, 255, 0];

/// The colour of a whole-number level's `heat` stop.
fn stop(level: f32) -> [u8; 3] {
    match level {
        l if l == 2.0 => LEVEL_2,
        l if l == 4.0 => LEVEL_4,
        l => panic!("no stop for level {l}"),
    }
}

#[test]
fn gpu_mip_level_a_one_level_map_reads_level_zero_however_far_it_is() {
    let Some(mut r) =
        crate::test_gpu::headless_or_skip(super::gpu_fixture::RES, super::gpu_fixture::RES)
    else {
        return;
    };
    // One texel at 8 texels to the pixel: level 3 unclamped.
    let (mut scene, cam) = wall();
    let asset = scene.materials.get_mut("Wall").unwrap();
    asset.base_color_map = Some(map_png("one_level", 1));
    let tiling = 8.0 * MAP as f32 * texel_to_pixel();
    asset.tiling = [tiling, tiling];
    near(
        shot(&mut r, &mut scene, Some(cam), "MipLevel"),
        LEVEL_0,
        "one-level map at level 3",
    );
}

#[test]
fn gpu_mip_level_a_map_tiled_past_its_last_level_reads_the_last_level() {
    let Some(mut r) =
        crate::test_gpu::headless_or_skip(super::gpu_fixture::RES, super::gpu_fixture::RES)
    else {
        return;
    };
    // A 16-texel map's last level is 4; this tiling is level 10 unclamped (red).
    let (mut scene, cam) = textured("past_last", 1024.0 * texel_to_pixel());
    near(
        shot(&mut r, &mut scene, Some(cam), "MipLevel"),
        LEVEL_4,
        "tiled far past the last level",
    );
}

/// `mapping::aniso_level`'s rule, in texels per pixel along each axis.
fn aniso_twin(a: f32, b: f32) -> f32 {
    let (longer, shorter) = (a.max(b), a.min(b));
    let clamp = TRILINEAR_ANISOTROPY as f32;
    shorter.max(longer / clamp).max(1e-12).log2()
}

#[test]
fn an_anisotropic_footprint_follows_its_shorter_axis_held_to_the_clamp() {
    assert_eq!(aniso_twin(1.0, 1.0), 0.0, "square: level 0");
    assert_eq!(aniso_twin(2.0, 2.0), 1.0, "square: the shorter axis");
    assert_eq!(
        aniso_twin(2.0, 1.0),
        0.0,
        "a 2:1 footprint filters two taps"
    );
    assert_eq!(aniso_twin(64.0, 1.0), 2.0, "four taps on the long axis");
    assert_eq!(
        aniso_twin(512.0, 1.0),
        5.0,
        "over the clamp, held to 16 taps"
    );
}

fn footprint(texels_u: f32, texels_v: f32) -> (Scene, u32) {
    let (mut scene, cam) = textured("footprint", 1.0);
    let t = texel_to_pixel();
    scene.materials.get_mut("Wall").unwrap().tiling = [texels_u * t, texels_v * t];
    (scene, cam)
}

#[test]
fn gpu_mip_level_an_eight_to_one_footprint_reads_the_shorter_axis() {
    let Some(mut r) =
        crate::test_gpu::headless_or_skip(super::gpu_fixture::RES, super::gpu_fixture::RES)
    else {
        return;
    };
    // 32 texels to the pixel across, 4 up: level 2 (blue). `longer` would read 5.
    let level = aniso_twin(32.0, 4.0);
    assert_eq!(level, 2.0);
    let (mut scene, cam) = footprint(32.0, 4.0);
    near(
        shot(&mut r, &mut scene, Some(cam), "MipLevel"),
        stop(level),
        "eight to one",
    );
}

#[test]
fn gpu_mip_level_a_thirty_two_to_one_footprint_is_held_to_the_clamp() {
    let Some(mut r) =
        crate::test_gpu::headless_or_skip(super::gpu_fixture::RES, super::gpu_fixture::RES)
    else {
        return;
    };
    // Past 16 to 1, held to 16 taps: level 2 (blue). Unclamped it would be 6 (yellow).
    let level = aniso_twin(64.0, 2.0);
    assert_eq!(level, 2.0);
    let (mut scene, cam) = footprint(64.0, 2.0);
    near(
        shot(&mut r, &mut scene, Some(cam), "MipLevel"),
        stop(level),
        "thirty-two to one",
    );
}
