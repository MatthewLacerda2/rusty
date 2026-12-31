//! A model brings vertices and triangles, UVs, its rig, weights and clips, and names; what it
//! looks like is a material's job.

use glam::Vec3;

use super::instantiate_asset;
use crate::authoring::material::set_slot;
use crate::prefab::{extract_prefab, instantiate_prefab};
use crate::rehydrate::{reimport_model, Rig};
use crate::{apply_scene_data, to_scene_data};
use rusty_asset::MaterialData;
use rusty_scene::{MaterialAsset, Scene};

/// Colours, vertex colours, a shape key, factors, textures (one not on disk), a camera and a light.
const DRESSED: &str = r#"{
  "asset": { "version": "2.0" },
  "extensionsUsed": [ "KHR_lights_punctual" ],
  "extensions": { "KHR_lights_punctual": { "lights": [ { "type": "point" } ] } },
  "scene": 0,
  "scenes": [ { "nodes": [ 0, 1, 2 ] } ],
  "nodes": [
    { "name": "Part", "mesh": 0 },
    { "name": "Eye", "camera": 0 },
    { "name": "Lamp", "extensions": { "KHR_lights_punctual": { "light": 0 } } }
  ],
  "cameras": [ { "type": "perspective", "perspective": { "yfov": 1.0, "znear": 0.1 } } ],
  "meshes": [ { "name": "Part", "primitives": [
    { "attributes": { "POSITION": 0, "COLOR_0": 0 }, "targets": [ { "POSITION": 0 } ],
      "material": 0 },
    { "attributes": { "POSITION": 0 }, "targets": [ { "POSITION": 0 } ],
      "material": 1 } ], "weights": [ 1.0 ] } ],
  "images": [ { "uri": "no_such.png" } ],
  "textures": [ { "source": 0 } ],
  "materials": [
    { "name": "tw_steel", "doubleSided": true, "emissiveFactor": [1.0, 0.5, 0.0],
      "pbrMetallicRoughness": { "baseColorFactor": [0.2, 0.6, 0.9, 1.0],
        "metallicFactor": 0.3, "roughnessFactor": 0.4, "baseColorTexture": { "index": 0 } },
      "normalTexture": { "index": 0 } },
    { "name": "tw_wood" }
  ],
  "accessors": [
    { "bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3",
      "min": [0.0, 0.0, 0.0], "max": [1.0, 1.0, 0.0] }
  ],
  "bufferViews": [ { "buffer": 0, "byteOffset": 0, "byteLength": 36 } ],
  "buffers": [ { "byteLength": 36,
    "uri": "data:application/octet-stream;base64,AAAAAAAAAAAAAAAAAACAPwAAAAAAAAAAAAAAAAAAgD8AAAAA" } ]
}
"#;

fn placed(file: &str) -> (Scene, u32, String) {
    let path = super::tests::write_gltf(file, DRESSED);
    let mut scene = Scene::new();
    let part = format!("{path}::Part");
    let id = instantiate_asset(&mut scene, &part, None, Vec3::ZERO).unwrap();
    (scene, id, path)
}

fn worn(scene: &Scene, id: u32) -> Vec<String> {
    scene.world.material(id).unwrap().materials.clone()
}

#[test]
fn a_model_brings_geometry_and_names_and_nothing_of_what_it_looks_like() {
    let (scene, id, path) = placed("dressed.gltf");
    let asset = rusty_asset::imported(std::path::Path::new(&path)).unwrap();
    let named = |name: &str| MaterialData {
        name: name.into(),
        ..MaterialData::default()
    };
    assert_eq!(asset.materials, [named("tw_steel"), named("tw_wood")]);
    let vertices = &asset.sub_meshes[0].vertices;
    assert!(vertices.iter().all(|v| v.color == [255; 4]), "unpainted");
    let reach = vertices.iter().flat_map(|v| v.position);
    assert_eq!(reach.fold(0.0, f32::max), 1.0, "the shape key moves none");
    assert_eq!(worn(&scene, id), ["tw_steel", "tw_wood"]);
    assert!(scene.materials.is_empty(), "nothing joins the library");
    assert!(scene.world.camera(id).is_none() && scene.world.light(id).is_none());
    assert_eq!(scene.world.ids().len(), 1);
}

#[test]
fn a_slot_wears_the_librarys_material_of_its_name_whenever_it_is_defined() {
    let (mut scene, id, _) = placed("worn.gltf");
    assert!(scene.material_entry_at(id, 0).is_none());
    let steel = MaterialAsset {
        roughness: 0.125,
        ..MaterialAsset::default()
    };
    scene.materials.insert("tw_steel".into(), steel);
    let (key, asset) = scene.material_entry_at(id, 0).expect("worn");
    assert_eq!((key, asset.roughness), ("tw_steel", 0.125));
}

#[test]
fn a_slot_pointed_elsewhere_is_kept_by_a_load_a_prefab_and_a_reimport() {
    let (mut scene, id, path) = placed("kept.gltf");
    scene
        .materials
        .insert("mine".into(), MaterialAsset::default());
    set_slot(&mut scene.world, &scene.materials, id, 1, "mine").unwrap();
    let expected = ["tw_steel", "mine"];

    let mut loaded = Scene::new();
    apply_scene_data(&mut loaded, to_scene_data(&scene));
    assert_eq!(worn(&loaded, id), expected);

    assert!(reimport_model(&mut loaded, &path, Rig::Rebuild) > 0);
    assert_eq!(worn(&loaded, id), expected);

    let prefab = extract_prefab(&loaded, id).unwrap();
    let mut other = Scene::new();
    let copy = instantiate_prefab(&mut other, &prefab, None);
    assert_eq!(worn(&other, copy), expected);
}
