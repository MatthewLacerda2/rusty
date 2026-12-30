use std::collections::BTreeSet;

use glam::{IVec3, Vec3};
use rusty_components::{LodGroupComponent, LodLevel};
use rusty_scene::Scene;

use super::place_hash;
use crate::gpu::uniforms::pack_detail_shift;

fn stood(scene: &mut Scene, at: Vec3) -> u32 {
    let id = scene.add_entity("House".into());
    scene.world.transform_mut(id).unwrap().position = at;
    scene.world.set_static(id, true);
    id
}

fn shift(scene: &Scene, id: u32) -> u32 {
    pack_detail_shift(place_hash(scene, id))
}

#[test]
fn copies_side_by_side_are_shifted_apart_and_the_same_level_always_alike() {
    let row = |_| {
        let mut scene = Scene::new();
        let ids: Vec<u32> = (0..64)
            .map(|i| stood(&mut scene, Vec3::X * 12.0 * i as f32))
            .collect();
        ids.iter()
            .map(|&id| shift(&scene, id))
            .collect::<Vec<u32>>()
    };
    let shifts = row(0);
    assert_eq!(row(1), shifts);
    let apart: BTreeSet<_> = shifts.iter().collect();
    assert!(apart.len() > 60, "{} of 64", apart.len());
}

#[test]
fn an_object_that_is_not_static_is_not_shifted() {
    let mut scene = Scene::new();
    let id = stood(&mut scene, Vec3::new(3.0, 0.0, 8.0));
    assert_ne!(shift(&scene, id), 0);
    scene.world.set_static(id, false);
    assert_eq!(shift(&scene, id), 0);
}

#[test]
fn no_origin_shift_moves_a_mark() {
    let mut scene = Scene::new();
    let mut ids = Vec::new();
    for i in 0..400 {
        // Many within a hair of a cell's edge, 0.315 m past each half.
        let at = Vec3::new(0.315 + 0.5 * i as f32, 0.1, -0.313 * i as f32);
        let root = stood(&mut scene, at);
        let child = stood(&mut scene, Vec3::new(0.7, 0.2, 0.013 * i as f32));
        scene.set_parent(child, Some(root)).unwrap();
        ids.extend([root, child]);
    }
    let all = |scene: &Scene| ids.iter().map(|&id| shift(scene, id)).collect::<Vec<_>>();
    let before = all(&scene);
    for steps in [IVec3::new(29, 0, -3), IVec3::new(-31, 0, 4)] {
        scene.shift_origin(steps);
        assert!(all(&scene) == before, "after {steps}");
    }
}

#[test]
fn the_levels_of_a_group_take_its_place() {
    let mut scene = Scene::new();
    let group = stood(&mut scene, Vec3::new(40.0, 0.0, 6.0));
    let levels = [Vec3::ZERO, Vec3::X * 2.0, Vec3::Y * 5.0].map(|at| {
        let id = stood(&mut scene, at);
        scene.set_parent(id, Some(group)).unwrap();
        id
    });
    let [fine, coarse, porch] = levels;
    let level = |id| LodLevel {
        renderers: vec![id],
        ..LodLevel::default()
    };
    let lod = LodGroupComponent {
        levels: vec![level(fine), level(coarse)],
        ..LodGroupComponent::default()
    };
    assert_ne!(shift(&scene, coarse), shift(&scene, group));
    scene.world.set_lod_group(group, Some(lod));
    assert_eq!(shift(&scene, fine), shift(&scene, group));
    assert_eq!(shift(&scene, coarse), shift(&scene, group));
    assert_ne!(shift(&scene, porch), shift(&scene, group), "in no level");
}
