use std::collections::BTreeMap;
use std::path::Path;

use glam::Vec3;
use rusty_scene::create::{create_entity, Primitive};
use rusty_scene::streaming::WorldManifest;
use rusty_scene::Scene;

use super::split_scene;

/// Cell 10. A street root (no bounds) holding boxes in three cells, a box under a box that sits
/// two cells over, an empty spawn and a lamp under the first box (both without bounds).
pub(super) fn city(dir: &Path) -> String {
    let mut scene = Scene::new();
    let street = create_entity(&mut scene, "Street", None);
    let mut place = |name: &str, primitive, at: Vec3, parent: Option<u32>| {
        let id = create_entity(&mut scene, name, primitive);
        scene.set_parent(id, parent).unwrap();
        scene.world.transform_mut(id).unwrap().position = at;
        id
    };
    let a = place(
        "A",
        Some(Primitive::Box),
        Vec3::new(5.0, 0.0, 5.0),
        Some(street),
    );
    let b = place(
        "B",
        Some(Primitive::Box),
        Vec3::new(15.0, 0.0, 5.0),
        Some(street),
    );
    place(
        "C",
        Some(Primitive::Box),
        Vec3::new(-5.0, 12.0, 5.0),
        Some(street),
    );
    place(
        "D",
        Some(Primitive::Box),
        Vec3::new(10.0, 0.0, 0.0),
        Some(b),
    );
    place("Lamp", None, Vec3::Y, Some(a));
    place("Spawn", None, Vec3::new(40.0, 0.0, 40.0), None);
    let path = dir.join("city.scene").to_string_lossy().into_owned();
    crate::save_to_file(&scene, &path).unwrap();
    path
}

pub(super) fn loaded(path: &Path) -> Scene {
    let mut scene = Scene::new();
    crate::load_from_file(&mut scene, &path.to_string_lossy()).unwrap();
    scene
}

/// Name to world position, of the entities holding a component (a pivot holds none).
fn whole(scene: &Scene) -> BTreeMap<String, Vec3> {
    let data = crate::to_scene_data(scene);
    let full = data
        .entities
        .iter()
        .filter(|e| e.mesh.is_some() || e.collider.is_some());
    full.map(|e| (e.name.clone(), scene.world.world_position(e.id)))
        .collect()
}

#[test]
fn each_bounded_entity_lands_in_the_cell_of_its_centre_and_the_rest_in_the_base() {
    let dir = rusty_test_support::temp::dir();
    let split = split_scene(&city(&dir), Vec3::splat(10.0)).unwrap();
    assert_eq!(Path::new(&split.manifest), dir.join("city.world.json"));
    let manifest = WorldManifest::load(&dir, "city.world.json").expect("stage 1 loads it");
    assert_eq!(manifest.base, "city_base.scene");
    assert_eq!(manifest.cell, Vec3::splat(10.0));
    let names: Vec<_> = manifest.pieces.iter().map(|p| p.scene.as_str()).collect();
    assert_eq!(
        names,
        [
            "city_-1_1_0.scene",
            "city_0_0_0.scene",
            "city_1_0_0.scene",
            "city_2_0_0.scene"
        ],
        "a cell with nothing in it writes no piece"
    );
    assert!(!dir.join("city_0_1_0.scene").exists());
    let held: Vec<Vec<String>> = names
        .iter()
        .map(|n| whole(&loaded(&dir.join(n))).into_keys().collect())
        .collect();
    assert_eq!(held, [["C"], ["A"], ["B"], ["D"]]);
    let base = loaded(&dir.join("city_base.scene"));
    assert!(whole(&base).is_empty(), "no bounded entity in the base");
    for name in ["Street", "Lamp", "Spawn"] {
        assert!(
            base.find_entity_by_name(name).is_some(),
            "{name} is in the base"
        );
    }
}

#[test]
fn the_pieces_and_the_base_together_put_every_entity_where_it_was() {
    let dir = rusty_test_support::temp::dir();
    let source = loaded(Path::new(&city(&dir)));
    split_scene(&dir.join("city.scene").to_string_lossy(), Vec3::splat(10.0)).unwrap();
    let manifest = WorldManifest::load(&dir, "city.world.json").unwrap();
    let files = std::iter::once(manifest.base.clone())
        .chain(manifest.pieces.iter().map(|p| p.scene.clone()));
    for file in files {
        let part = loaded(&dir.join(&file));
        for id in part.world.ids().to_vec() {
            let name = part.world.name(id).unwrap().to_string();
            let original = source.find_entity_by_name(&name).unwrap();
            let (here, there) = (
                part.world.world_position(id),
                source.world.world_position(original),
            );
            assert!(
                here.distance(there) < 1e-4,
                "{name} in {file}: {here} vs {there}"
            );
            let parent = |s: &Scene, id| {
                s.world
                    .parent_id(id)
                    .and_then(|p| s.world.name(p).map(|n| n.to_string()))
            };
            assert_eq!(
                parent(&part, id),
                parent(&source, original),
                "{name}'s parent in {file}"
            );
        }
    }
    let d = loaded(&dir.join("city_2_0_0.scene"));
    let b = d
        .find_entity_by_name("B")
        .expect("D's parent copied as a pivot");
    assert!(d.world.mesh(b).is_none() && d.world.collider(b).is_none());
}
