//! What loads right only in one file stays in one: instances, bone attachments, Animators.

use std::path::Path;

use glam::Vec3;
use rusty_components::AnimatorComponent;
use rusty_scene::create::{create_entity, Primitive};
use rusty_scene::Scene;
use rusty_test_support::models::{skinned_buffer, SKINNED_GLTF, TRIANGLE_GLTF};

use super::split_scene;
use super::tests::loaded;

/// Every file the split wrote, base first, by name.
fn files(dir: &Path, stem: &str) -> Vec<(String, Scene)> {
    let manifest = rusty_scene::streaming::WorldManifest::load(dir, &format!("{stem}.world.json"));
    let manifest = manifest.unwrap();
    let names = std::iter::once(manifest.base).chain(manifest.pieces.into_iter().map(|p| p.scene));
    names.map(|n| (n.clone(), loaded(&dir.join(n)))).collect()
}

fn count(scene: &Scene, name: &str) -> usize {
    let ids = scene.world.ids().iter();
    ids.filter(|&&id| scene.world.name(id).is_some_and(|n| *n == name))
        .count()
}

fn save(scene: &Scene, dir: &Path, stem: &str) -> String {
    let path = dir
        .join(format!("{stem}.scene"))
        .to_string_lossy()
        .into_owned();
    crate::save_to_file(scene, &path).unwrap();
    path
}

#[test]
fn a_model_instance_goes_whole_to_one_piece_and_loads_each_part_once() {
    let dir = rusty_test_support::temp::dir();
    // An empty root node over two meshes two cells apart.
    let nodes = r#""nodes": [
        { "name": "Building", "children": [1, 2] },
        { "name": "West", "mesh": 0, "translation": [5.0, 0.0, 5.0] },
        { "name": "East", "mesh": 0, "translation": [25.0, 0.0, 5.0] }
    ]"#;
    let gltf = TRIANGLE_GLTF.replace(r#""nodes": [ { "mesh": 0 } ]"#, nodes);
    let model = dir.join("building.gltf");
    std::fs::write(&model, gltf).unwrap();
    let mut scene = Scene::new();
    let model = model.to_string_lossy();
    crate::asset_instance::instantiate_asset(&mut scene, &model, None, Vec3::ZERO).unwrap();
    split_scene(&save(&scene, &dir, "town"), Vec3::splat(10.0)).unwrap();
    let files = files(&dir, "town");
    for (file, part) in &files {
        let (west, east) = (count(part, "West"), count(part, "East"));
        assert!(
            west == east && west <= 1,
            "{file}: West {west}, East {east}"
        );
    }
    let holding: Vec<_> = files
        .iter()
        .filter(|(_, s)| count(s, "West") == 1)
        .collect();
    assert_eq!(holding.len(), 1, "one file holds the instance");
    assert_eq!(
        holding[0].0, "town_1_0_0.scene",
        "the cell of its union's centre"
    );
}

#[test]
fn what_hangs_from_a_bone_goes_with_its_skeleton_and_keeps_its_place() {
    let dir = rusty_test_support::temp::dir();
    std::fs::write(dir.join("model.bin"), skinned_buffer()).unwrap();
    let model = dir.join("model.gltf");
    std::fs::write(&model, SKINNED_GLTF).unwrap();
    let mut scene = Scene::new();
    let at = Vec3::new(5.0, 0.0, 5.0);
    crate::asset_instance::instantiate_asset(&mut scene, &model.to_string_lossy(), None, at)
        .unwrap();
    let owner = scene.skinned_ids()[0];
    let bone = scene.find_bone(owner, "Joint1").unwrap();
    // An unbounded socket, and a gun whose centre is two cells from the character's.
    for (name, primitive, local) in [
        ("Socket", None, Vec3::Y),
        ("Gun", Some(Primitive::Box), Vec3::X * 20.0),
    ] {
        let id = create_entity(&mut scene, name, primitive);
        scene.set_parent(id, Some(bone)).unwrap();
        scene.world.transform_mut(id).unwrap().position = local;
    }
    let world = |s: &Scene, name| s.world.world_position(s.find_entity_by_name(name).unwrap());
    let (socket, gun) = (world(&scene, "Socket"), world(&scene, "Gun"));
    split_scene(&save(&scene, &dir, "squad"), Vec3::splat(10.0)).unwrap();
    let files = files(&dir, "squad");
    let skinned: Vec<_> = files
        .iter()
        .filter(|(_, s)| !s.skinned_ids().is_empty())
        .collect();
    assert_eq!(skinned.len(), 1, "one file holds the skeleton");
    let (file, part) = skinned[0];
    assert!(
        world(part, "Socket").distance(socket) < 1e-4,
        "{file}: the socket moved"
    );
    assert!(
        world(part, "Gun").distance(gun) < 1e-4,
        "{file}: the gun moved"
    );
    for (file, part) in files.iter().filter(|(f, _)| f != file) {
        assert_eq!(count(part, "Socket") + count(part, "Gun"), 0, "{file}");
    }
}

#[test]
fn an_animator_keeps_its_hierarchy_in_its_file() {
    let dir = rusty_test_support::temp::dir();
    let mut scene = Scene::new();
    let rig = create_entity(&mut scene, "Rig", None);
    scene
        .world
        .set_animator(rig, Some(AnimatorComponent::default()));
    let body = create_entity(&mut scene, "Body", Some(Primitive::Box));
    scene.set_parent(body, Some(rig)).unwrap();
    scene.world.transform_mut(body).unwrap().position = Vec3::new(25.0, 0.0, 5.0);
    split_scene(&save(&scene, &dir, "zoo"), Vec3::splat(10.0)).unwrap();
    let piece = loaded(&dir.join("zoo_2_0_0.scene"));
    let rig = piece.find_entity_by_name("Rig").unwrap();
    assert!(
        piece.world.animator(rig).is_some(),
        "the Animator is whole beside its body"
    );
    assert!(loaded(&dir.join("zoo_base.scene"))
        .find_entity_by_name("Rig")
        .is_none());
}
