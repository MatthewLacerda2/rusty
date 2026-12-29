//! A texture on static objects is judged as on ones drawn item by item.

use glam::{Quat, Vec3};

use super::tests::rows;
use crate::scene::fixture::{frame, yard, RES};
use rusty_asset::MapRef;
use rusty_components::{MaterialAsset, MaterialComponent};
use rusty_scene::create::{create_entity, Primitive};
use rusty_scene::Scene;

const WALLS: usize = 5;

fn map(i: usize) -> MapRef {
    let path = rusty_test_support::temp::dir().join(format!("street_{i}.png"));
    image::RgbaImage::new(64, 32).save(&path).expect("an image");
    MapRef::new(path.to_string_lossy().into_owned())
}

/// Long walls, each turned its own way, two to a map.
fn street(fixed: bool) -> Scene {
    let mut scene = yard(0);
    for i in 0..WALLS * 2 {
        let id = create_entity(&mut scene, "Wall", Some(Primitive::Box));
        let mut at = scene.world.transform_mut(id).unwrap();
        at.position = Vec3::new(i as f32 * 0.8 - 4.0, 0.0, -9.0 - i as f32);
        at.scale = Vec3::new(0.3, 4.0, 7.0 + i as f32);
        at.rotation = Quat::from_rotation_y(0.4 * i as f32);
        drop(at);
        let name = format!("wall_{}", i % WALLS);
        let asset = MaterialAsset {
            base_color_map: Some(map(i % WALLS)),
            tiling: [i as f32 + 1.0, 2.0],
            ..Default::default()
        };
        scene.materials.insert(name.clone(), asset);
        let worn = Some(MaterialComponent::new(name));
        scene.world.set_material(id, worn);
        scene.world.set_static(id, fixed);
    }
    scene
}

#[test]
fn gpu_static_walls_drawn_from_kept_rows_need_what_moving_ones_do() {
    let mut needs = [false, true].map(|fixed| {
        let mut r = crate::test_gpu::headless_or_skip(RES, RES)?;
        r.stream_textures(true);
        let scene = street(fixed);
        frame(&mut r, &scene);
        frame(&mut r, &scene);
        let kept = if fixed { WALLS * 2 } else { 0 };
        assert_eq!(rows(&r, &scene).len(), kept);
        Some(r.streaming.needs())
    });
    let [Some(moving), Some(fixed)] = needs.each_mut().map(Option::take) else {
        return;
    };
    assert_eq!(moving.len(), WALLS);
    assert!(moving.iter().all(|n| n.is_some_and(f32::is_finite)));
    assert_eq!(moving, fixed);
}
