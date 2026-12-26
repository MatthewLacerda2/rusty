//! A streamed map's levels re-pack the hit-map array's layer only where they show: below
//! the layer's size, that one layer; above it, nothing. A second worn map, one texel and so
//! never streamed, keeps its layer: a whole-array re-pack counts two.

use super::super::fixture::MIRROR;
use super::{room, shot};
use crate::Renderer;
use rusty_asset::MapRef;
use rusty_scene::Scene;

pub(super) fn checker(side: u32, name: &str) -> MapRef {
    let img = image::RgbaImage::from_fn(side, side, |x, y| {
        let on = (x / 16 + y / 16) % 2 == 0;
        image::Rgba(if on {
            [230, 40, 40, 255]
        } else {
            [40, 230, 40, 255]
        })
    });
    let path = rusty_test_support::temp::dir().join(format!("rusty_ssr_rays_{name}.png"));
    img.save(&path).unwrap();
    MapRef::new(path.to_string_lossy().into_owned())
}

fn dropped(r: &Renderer, map: &MapRef) -> u32 {
    r.gpu_textures[map].mips.expect("a streamed map").dropped
}

/// Layers packed by a shot after `step`.
fn packs(r: &mut Renderer, scene: &Scene, step: impl FnOnce(&mut Renderer)) -> usize {
    step(r);
    let before = r.ray_layers_packed();
    shot(r, scene);
    r.ray_layers_packed() - before
}

#[test]
fn gpu_streaming_a_worn_map_repacks_only_its_layer_and_only_below_the_layer_size() {
    let Some(mut r) = super::super::fixture::renderer() else {
        return;
    };
    // The cube is off screen: unseen, streaming leaves its levels where the steps put them.
    r.stream_textures(true);
    let (map, still) = (checker(1024, "streamed"), checker(1, "still"));
    let mut scene = room(MIRROR, true, |_| {});
    scene.materials.get_mut("cube").unwrap().base_color_map = Some(map.clone());
    scene.materials.get_mut("floor").unwrap().base_color_map = Some(still.clone());
    assert_eq!(
        packs(&mut r, &scene, |_| {}),
        2,
        "both worn maps are packed"
    );
    assert!(
        r.gpu_textures[&still].mips.is_none(),
        "one texel: never streamed"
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

#[test]
fn gpu_the_hit_map_array_lets_go_of_its_layers_when_no_map_is_worn() {
    let Some(mut r) = super::super::fixture::renderer() else {
        return;
    };
    let mut scene = room(MIRROR, true, |_| {});
    let worn = [("cube", "worn_a"), ("floor", "worn_b")];
    for (material, name) in worn {
        scene.materials.get_mut(material).unwrap().base_color_map = Some(checker(64, name));
    }
    shot(&mut r, &scene);
    assert_eq!(r.ray_array_layers(), Some(2), "a layer each");
    for (material, _) in worn {
        scene.materials.get_mut(material).unwrap().base_color_map = None;
    }
    shot(&mut r, &scene);
    assert_eq!(
        r.ray_array_layers().unwrap_or(1),
        1,
        "no map worn: the array shrinks to its one placeholder layer"
    );
}
