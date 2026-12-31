use glam::Vec3;

use super::tests::{child, spawn_file, KIT};
use crate::asset_instance::set_model_scale_factor;
use crate::serialize::{apply_scene_data, to_scene_data};
use crate::snapshot::SceneSnapshot;
use rusty_scene::Scene;

const RED: [f32; 3] = [1.0, 0.0, 0.0];

fn wood_kit() -> String {
    KIT.replace(
        r#"{ "name": "WallMesh", "primitives": [ { "attributes": { "POSITION": 0 } } ] }"#,
        r#"{ "name": "WallMesh", "primitives": [ { "attributes": { "POSITION": 0 }, "material": 0 } ] }"#,
    )
    .replace(r#""meshes": ["#, r#""materials": [ { "name": "Wood" } ], "meshes": ["#)
}

/// Defines `key`, as a project does for a name its model brings.
fn define(scene: &mut Scene, key: &str) {
    scene
        .materials
        .entry(key.to_string())
        .or_default()
        .base_color = RED;
}

fn wall_key(scene: &Scene, root: u32) -> String {
    let wall = child(scene, child(scene, root, "Kit"), "Wall");
    scene.world.material(wall).unwrap().materials[0].clone()
}

fn wall_material(scene: &Scene, root: u32) -> (String, [f32; 3], Vec<String>) {
    let key = wall_key(scene, root);
    let colour = scene.materials[&key].base_color;
    let prefix = format!("{key} (");
    let copies = scene.materials.keys().filter(|k| k.starts_with(&prefix));
    let copies = copies.cloned().collect();
    (key, colour, copies)
}

#[test]
fn a_recoloured_part_keeps_its_colour_through_stop_load_and_scale() {
    for (file, part) in [
        ("rusty_1637_wood.gltf", true),
        ("rusty_1637_bare.gltf", false),
    ] {
        let gltf = match part {
            true => wood_kit(),
            false => KIT.to_string(),
        };
        let (mut scene, root) = spawn_file(file, &gltf, Vec3::ZERO);
        let key = wall_key(&scene, root);
        let default = key.ends_with("::#default");
        assert!(if part { key == "Wood" } else { default }, "{key}");
        define(&mut scene, &key);

        let snapshot = SceneSnapshot::capture(&scene);
        snapshot.restore(&mut scene);
        assert_eq!(
            wall_material(&scene, root),
            (key.clone(), RED, vec![]),
            "Stop"
        );

        for _ in 0..2 {
            let data = to_scene_data(&scene);
            scene = Scene::new();
            apply_scene_data(&mut scene, data);
            assert_eq!(
                wall_material(&scene, root),
                (key.clone(), RED, vec![]),
                "load"
            );
        }

        let path = scene.world.prefab_link(root).unwrap().source.clone();
        assert!(set_model_scale_factor(&mut scene, &path, 0.5).unwrap() > 0);
        assert_eq!(
            wall_material(&scene, root),
            (key.clone(), RED, vec![]),
            "scale"
        );
    }
}

#[test]
fn a_second_spawn_shares_the_edited_material() {
    let (mut scene, root) = spawn_file("rusty_1637_wood2.gltf", &wood_kit(), Vec3::ZERO);
    let key = wall_key(&scene, root);
    define(&mut scene, &key);
    let path = scene.world.prefab_link(root).unwrap().source.clone();
    let asset = rusty_asset::imported(std::path::Path::new(&path)).unwrap();
    let again = super::instantiate_model(&mut scene, &path, &asset, Vec3::X);
    assert_eq!(wall_material(&scene, again), (key, RED, vec![]));
}

#[test]
fn a_lone_sub_object_spawn_keeps_the_edited_material() {
    let (mut scene, root) = spawn_file("rusty_1637_wood3.gltf", &wood_kit(), Vec3::ZERO);
    let key = wall_key(&scene, root);
    define(&mut scene, &key);
    let path = scene.world.prefab_link(root).unwrap().source.clone();
    let sub = format!("{path}::WallMesh");
    let lone = crate::asset_instance::instantiate_asset(&mut scene, &sub, None, Vec3::X);
    assert!(lone.is_ok(), "{lone:?}");
    assert_eq!(wall_material(&scene, root), (key, RED, vec![]));
}
