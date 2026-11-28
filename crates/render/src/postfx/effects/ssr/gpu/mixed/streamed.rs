//! A streamed map's levels re-pack the hit-map array's layer only where they show: below
//! the layer's size, that one layer; above it, nothing.

use super::super::fixture::MIRROR;
use super::{room, shot};
use crate::Renderer;
use rusty_asset::MapRef;
use rusty_scene::Scene;

fn checker(side: u32) -> MapRef {
    let img = image::RgbaImage::from_fn(side, side, |x, y| {
        let on = (x / 16 + y / 16) % 2 == 0;
        image::Rgba(if on {
            [230, 40, 40, 255]
        } else {
            [40, 230, 40, 255]
        })
    });
    let path = rusty_test_support::temp::dir().join("rusty_ssr_rays_streamed.png");
    img.save(&path).unwrap();
    MapRef::new(path.to_string_lossy().into_owned())
}

fn dropped(r: &Renderer, map: &MapRef) -> u32 {
    r.gpu_textures[map].mips.expect("a streamed map").dropped
}

/// Layers packed by a shot after `step`.
fn packs(r: &mut Renderer, scene: &Scene, step: impl FnOnce(&mut Renderer)) -> usize {
    step(r);
    let before = r.ssr_layers_packed();
    shot(r, scene);
    r.ssr_layers_packed() - before
}

#[test]
fn gpu_streaming_a_worn_map_repacks_only_its_layer_and_only_below_the_layer_size() {
    let Some(mut r) = super::super::fixture::renderer() else {
        return;
    };
    // The cube is off screen: unseen, streaming leaves its levels where the steps put them.
    r.stream_textures(true);
    let map = checker(1024);
    let mut scene = room(MIRROR, true, |_| {});
    scene.materials.get_mut("cube").unwrap().base_color_map = Some(map.clone());
    assert_eq!(
        packs(&mut r, &scene, |_| {}),
        1,
        "the one worn map is packed"
    );
    assert_eq!(dropped(&r, &map), 0);
    assert_eq!(packs(&mut r, &scene, |r| r.stream_down(&map, 1)), 0, "512²");
    assert_eq!(packs(&mut r, &scene, |r| r.stream_down(&map, 1)), 0, "256²");
    assert_eq!(dropped(&r, &map), 2);
    assert_eq!(packs(&mut r, &scene, |r| r.stream_down(&map, 1)), 1, "128²");
    let mut back = 0;
    for _ in 0..100 {
        back += packs(&mut r, &scene, |r| r.stream_up(&map, 1));
        if dropped(&r, &map) == 1 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(dropped(&r, &map), 1, "read back to 512²");
    assert_eq!(back, 1, "back above the layer size, its layer once more");
}
