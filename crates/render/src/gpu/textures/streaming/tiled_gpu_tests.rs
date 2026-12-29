//! A tiled wall drops the levels one repeat cannot show, and draws the same picture.

use glam::Vec3;

use super::gpu_tests::{boxes, draw, dropped, settle, starve};
use super::sight::HOLD;
use crate::Renderer;
use rusty_asset::MapRef;
use rusty_components::UvMapping;
use rusty_scene::Scene;

const RES: u32 = 256;
const SIDE: u32 = 512;

/// Each texel its own shade, so a level too few shows.
fn speckle(name: &str) -> MapRef {
    let path = rusty_test_support::temp::dir().join(format!("{name}.png"));
    let shade = |x: u32, y: u32, i: u32| {
        let h = (x * 7919 + y * 104_729 + i * 1299).wrapping_mul(2_654_435_761);
        (h >> 24) as u8
    };
    let image = image::RgbaImage::from_fn(SIDE, SIDE, |x, y| {
        // Blots of every size, for contrast at every level.
        let at = |i: u32| {
            (0..8)
                .map(|s| u32::from(shade(x >> s, y >> s, i + s)))
                .sum::<u32>()
                / 8
        };
        image::Rgba([at(0) as u8, at(20) as u8, at(40) as u8, 255])
    });
    image.save(&path).expect("a test image");
    MapRef::new(path.to_string_lossy().into_owned())
}

/// A wall 20 m a side and `z` ahead, the map repeated `tiling` times each way.
fn wall(map: &MapRef, z: f32, tiling: f32) -> Scene {
    let mut scene = boxes(&[(map, z)]);
    let id = scene.find_entity_by_name("Box_0").unwrap();
    scene.world.transform_mut(id).unwrap().scale = Vec3::new(20.0, 20.0, 0.2);
    scene.materials.get_mut("m0").unwrap().tiling = [tiling; 2];
    scene
}

/// Levels left out once only the need holds them, and the picture then.
fn streamed(r: &mut Renderer, scene: &Scene, map: &MapRef) -> (u32, Vec<u8>) {
    starve(r, scene, RES, &[map]);
    settle(r, scene, RES, &[map]);
    (dropped(r, map), draw(r, scene, RES))
}

fn furthest(a: &[u8], b: &[u8]) -> u8 {
    let apart = a.iter().zip(b).map(|(a, b)| a.abs_diff(*b));
    apart.max().unwrap()
}

#[test]
fn gpu_a_tiled_wall_drops_levels_and_draws_the_same_picture() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let projected = |map: &MapRef| {
        let mut scene = wall(map, 20.0, 1.0);
        let m = scene.materials.get_mut("m0").unwrap();
        (m.uv_mapping, m.world_size) = (UvMapping::Triplanar, 2.0);
        scene
    };
    let maps = ["tiled", "finely", "triplanar"].map(speckle);
    let cases = [
        (wall(&maps[0], 20.0, 5.0), 2),
        (wall(&maps[1], 20.0, 10.0), 3),
        (projected(&maps[2]), 1),
    ];
    for ((scene, least), map) in cases.into_iter().zip(&maps) {
        let what = map.as_str();
        r.stream_textures(false);
        settle(&mut r, &scene, RES, &[map]);
        assert_eq!(dropped(&r, map), 0);
        let whole = draw(&mut r, &scene, RES);
        r.stream_textures(true);
        let (levels, picture) = streamed(&mut r, &scene, map);
        let apart = furthest(&whole, &picture);
        eprintln!("[stream] {what}: {levels} levels left out, {apart} of 255 apart");
        assert!(levels >= least, "{what}: only {levels} left out");
        assert!(apart <= 1, "{what}: {apart} of 255 apart");
        r.stream_down(map, levels + 3);
        let blurred = draw(&mut r, &scene, RES);
        assert!(furthest(&whole, &blurred) > 8, "{what}: the map shows");
    }
}

#[test]
fn gpu_an_untiled_wall_keeps_every_level_and_a_tiling_moved_by_a_script_is_followed() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    r.stream_textures(true);
    let map = speckle("tiling_moved");
    let mut scene = wall(&map, 8.0, 1.0);
    assert_eq!(streamed(&mut r, &scene, &map).0, 0, "one repeat, 20 m wide");
    scene.materials.get_mut("m0").unwrap().tiling = [20.0; 2];
    for _ in 0..HOLD {
        draw(&mut r, &scene, RES);
    }
    assert!(streamed(&mut r, &scene, &map).0 >= 2, "a metre a repeat");
    scene.materials.get_mut("m0").unwrap().tiling = [1.0; 2];
    settle(&mut r, &scene, RES, &[&map]);
    assert_eq!(dropped(&r, &map), 0, "read again within a frame");
}
