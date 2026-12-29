//! A ray hit reads its material's base colour and emissive maps from the packed array, and
//! its mesh's vertex colours from the tree.

use super::super::fixture::{place, MIRROR};
use super::{mean, room, shot, ABOVE};
use glam::Vec3;
use rusty_scene::Scene;

pub(super) fn green_map() -> String {
    let img = image::RgbaImage::from_pixel(8, 8, image::Rgba([20, 220, 20, 255]));
    let path = rusty_test_support::temp::dir().join("rusty_ssr_rays_green.png");
    img.save(&path).unwrap();
    path.to_string_lossy().into_owned()
}

#[test]
fn gpu_mixed_shades_a_hit_with_its_base_colour_map() {
    let Some(mut r) = super::super::fixture::renderer() else {
        return;
    };
    let lit = |map: Option<String>| {
        let mut s = room(MIRROR, true, |_| {});
        let cube = s.materials.get_mut("cube").unwrap();
        (cube.emissive, cube.base_color) = ([0.0; 3], [1.0; 3]);
        cube.base_color_map = map.map(Into::into);
        s
    };
    let plain = mean(&shot(&mut r, &lit(None)));
    let mapped = mean(&shot(&mut r, &lit(Some(green_map()))));
    eprintln!("[ssr] mixed base colour: plain {plain:?}, mapped {mapped:?}");
    assert!(plain[1] > 20, "the plain cube is lit: {plain:?}");
    assert!(
        mapped[1] > mapped[0] + 20 && mapped[1] > mapped[2] + 20,
        "the green map: {mapped:?}"
    );
}

#[test]
fn gpu_mixed_shades_a_hit_with_its_emissive_map() {
    let Some(mut r) = super::super::fixture::renderer() else {
        return;
    };
    let glowing = |map: Option<String>| {
        let mut s = room(MIRROR, true, |_| {});
        let cube = s.materials.get_mut("cube").unwrap();
        (cube.emissive, cube.base_color) = ([4.0; 3], [0.0; 3]);
        cube.emissive_map = map.map(Into::into);
        s
    };
    let plain = mean(&shot(&mut r, &glowing(None)));
    let mapped = mean(&shot(&mut r, &glowing(Some(green_map()))));
    eprintln!("[ssr] mixed emissive: plain {plain:?}, mapped {mapped:?}");
    assert!(plain[0] > 20, "the plain cube glows white: {plain:?}");
    assert!(
        mapped[1] > mapped[0] + 20 && mapped[1] > mapped[2] + 20,
        "the green map masks the glow: {mapped:?}"
    );
}

/// The factor scales the map back to the plain glow: clamped at 1, it would be 50 times darker.
/// As many maps are worn throughout: only the array's format changes, there and back.
#[test]
fn gpu_mixed_shades_a_hit_with_an_emissive_map_above_one_at_its_value() {
    let Some(mut r) = super::super::fixture::renderer() else {
        return;
    };
    let glowing = |emissive: f32, map: &str| {
        let mut s = room(MIRROR, true, |_| {});
        let cube = s.materials.get_mut("cube").unwrap();
        (cube.emissive, cube.base_color) = ([emissive; 3], [0.0; 3]);
        cube.base_color_map = Some(green_map().into());
        cube.emissive_map = Some(map.to_string().into());
        s
    };
    let white = rusty_test_support::temp::dir().join("rusty_ssr_rays_white.png");
    let texels = image::RgbaImage::from_pixel(8, 8, image::Rgba([255; 4]));
    texels.save(&white).unwrap();
    let white = white.to_string_lossy();
    let plain = mean(&shot(&mut r, &glowing(0.5, &white)));
    let mapped = mean(&shot(&mut r, &glowing(0.01, &crate::test_gpu::hdr_map())));
    let back = mean(&shot(&mut r, &glowing(0.5, &white)));
    eprintln!("[ssr] mixed HDR emissive: plain {plain:?}, mapped {mapped:?}, back {back:?}");
    assert!(plain[0] > 20 && plain[0] < 250, "between: {plain:?}");
    let near = |c: usize| (plain[c] - mapped[c]).abs() <= 4;
    assert!((0..3).all(near), "{mapped:?} for {plain:?}");
    assert_eq!(back, plain, "the 8-bit map again");
}

/// The room, its cube white and lit, each vertex coloured by its local x.
fn coloured(color: impl Fn(f32) -> [u8; 4]) -> Scene {
    let mut s = room(MIRROR, true, |_| {});
    let cube = s.materials.get_mut("cube").unwrap();
    (cube.emissive, cube.base_color) = ([0.0; 3], [1.0; 3]);
    let id = s.find_entity_by_name("Cube").unwrap();
    // Narrow enough for the reflection to show both ends of a gradient along x.
    place(&mut s, id, ABOVE, Vec3::new(1.5, 1.0, 4.0));
    crate::test_gpu::paint(&mut s, id, |v| color(v.position[0]));
    s
}

#[test]
fn gpu_mixed_shades_a_hit_with_its_vertex_colour_as_with_a_base_colour() {
    let Some(mut r) = super::super::fixture::renderer() else {
        return;
    };
    let vertex = mean(&shot(&mut r, &coloured(|_| [230, 102, 26, 255])));
    let mut tinted = coloured(|_| [255; 4]);
    tinted.materials.get_mut("cube").unwrap().base_color = [230.0, 102.0, 26.0].map(|c| c / 255.0);
    let tint = mean(&shot(&mut r, &tinted));
    let mut ignored = coloured(|_| [230, 102, 26, 255]);
    let id = ignored.find_entity_by_name("Cube").unwrap();
    crate::test_gpu::show_paint(&mut ignored, id, false);
    let ignored = mean(&shot(&mut r, &ignored));
    let white = mean(&shot(&mut r, &coloured(|_| [255; 4])));
    assert_eq!(ignored, white, "a material that asks for none");
    let [left, right] = super::metallic::halves(&shot(
        &mut r,
        &coloured(|x| {
            if x < 0.0 {
                [0, 255, 0, 255]
            } else {
                [0, 0, 255, 255]
            }
        }),
    ));
    eprintln!("[ssr] mixed vertex colour {vertex:?}, base {tint:?}; {left:?} | {right:?}");
    assert!(tint[0] > tint[2] + 10, "the tint shows: {tint:?}");
    let near = |c: usize| (vertex[c] - tint[c]).abs() <= 1;
    assert!((0..3).all(near), "{vertex:?} against {tint:?}");
    assert!(
        left[1] > right[1] + 5 && right[2] > left[2] + 15,
        "green to blue along x: {left:?} | {right:?}"
    );
}
