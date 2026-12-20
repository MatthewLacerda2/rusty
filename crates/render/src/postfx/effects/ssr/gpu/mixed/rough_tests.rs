//! A metal hit reads its probe at its own roughness, its roughness map's included: the probe's
//! sharp mip is green, its blurred one red.

use glam::Vec3;

use super::specular_tests::{cube, probe_cube, probed, reading, METAL};
use rusty_scene::Scene;

/// Roughness in green (glTF's), 0 all over.
fn smooth_map() -> String {
    let img = image::RgbaImage::from_pixel(8, 8, image::Rgba([255, 0, 255, 255]));
    let path = rusty_test_support::temp::dir().join("rusty_ssr_rays_smooth.png");
    img.save(&path).unwrap();
    path.to_string_lossy().into_owned()
}

fn metal(roughness: f32, map: Option<&str>) -> Scene {
    let mut s = cube(METAL, |c| {
        c.roughness = roughness;
        c.roughness_map = map.map(|m| m.to_string().into());
    });
    let mips = [Vec3::new(0.02, 0.6, 0.02), Vec3::new(0.6, 0.02, 0.02)];
    probed(&mut s, &probe_cube("ssr_rays_two_mip_probe.ktx2", &mips));
    s
}

fn green(c: [i32; 3]) -> bool {
    c[1] > c[0] + 40 && c[1] > c[2] + 40
}

fn red(c: [i32; 3]) -> bool {
    c[0] > c[1] + 40 && c[0] > c[2] + 40
}

#[test]
fn gpu_mixed_a_metal_hit_reads_its_probe_at_its_roughness_and_roughness_map() {
    let Some(mut r) = super::super::fixture::renderer() else {
        return;
    };
    let sharp = reading(&mut r, "roughness 0", &metal(0.0, None));
    assert!(green(sharp), "the sharp mip: {sharp:?}");
    let blurred = reading(&mut r, "roughness 1", &metal(1.0, None));
    assert!(red(blurred), "the blurred mip: {blurred:?}");
    let map = smooth_map();
    let mapped = reading(&mut r, "roughness 1, a map of 0", &metal(1.0, Some(&map)));
    assert!(green(mapped), "the map smooths it: {mapped:?}");
}
