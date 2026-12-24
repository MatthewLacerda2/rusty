use std::path::{Path, PathBuf};

use glam::Vec3;
use rusty_scene::create::{create_entity, Primitive};
use rusty_scene::streaming::{StandIn, WorldManifest};
use rusty_scene::Scene;

use super::*;

/// A box in each of two cells and a light-only object in the base, cut 10 m, as
/// `city.world.json`. Under `target/`, inside the project the crate's tests run in.
fn world(name: &str) -> PathBuf {
    let dir = Path::new("target/stand-in-bake").join(name);
    if dir.is_dir() {
        std::fs::remove_dir_all(&dir).unwrap();
    }
    std::fs::create_dir_all(&dir).unwrap();
    let mut scene = Scene::new();
    for x in [5.0, 15.0] {
        let id = create_entity(&mut scene, &format!("Box{x}"), Some(Primitive::Box));
        scene.world.transform_mut(id).unwrap().position = Vec3::new(x, 0.0, 5.0);
        scene.world.set_static(id, true);
    }
    let path = dir.join("city.scene").to_string_lossy().into_owned();
    rusty_edit::save_to_file(&scene, &path).unwrap();
    rusty_edit::split::split_scene(&path, Vec3::splat(10.0)).unwrap();
    dir
}

fn bake(dir: &Path) -> Result<usize, String> {
    let manifest = dir.join("city.world.json");
    let settings = StandInSettings {
        atlas_edge: 32,
        ..Default::default()
    };
    bake_stand_ins(Path::new(""), &manifest.to_string_lossy(), &settings)
}

fn listed(dir: &Path) -> Vec<Option<String>> {
    let manifest = dir.join("city.world.json");
    let world = WorldManifest::load(Path::new(""), &manifest.to_string_lossy()).unwrap();
    world.pieces.into_iter().map(|p| p.stand_in).collect()
}

/// Every file of the folder, by name.
fn files(dir: &Path) -> Vec<(String, Vec<u8>)> {
    let mut out: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| {
            let path = e.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            (name, std::fs::read(path).unwrap())
        })
        .collect();
    out.sort();
    out
}

#[test]
fn each_piece_gets_a_stand_in_and_a_second_bake_writes_the_same_bytes() {
    let dir = world("twice");
    assert_eq!(bake(&dir), Ok(2));
    let names = listed(&dir);
    assert_eq!(
        names,
        ["city_0_0_0.scene.hlod", "city_1_0_0.scene.hlod"].map(|n| Some(n.to_string()))
    );
    for name in names.into_iter().flatten() {
        StandIn::load(&dir.join(name)).unwrap();
    }
    let first = files(&dir);
    assert_eq!(bake(&dir), Ok(2));
    assert_eq!(files(&dir), first);
}

#[test]
fn a_listed_stand_in_that_is_gone_is_written_again() {
    let dir = world("gone");
    bake(&dir).unwrap();
    std::fs::remove_file(dir.join("city_0_0_0.scene.hlod")).unwrap();
    assert_eq!(bake(&dir), Ok(2));
    assert!(dir.join("city_0_0_0.scene.hlod").is_file());
}

#[test]
fn a_piece_that_shows_nothing_loses_its_file_and_its_line() {
    let dir = world("empty");
    bake(&dir).unwrap();
    let piece = dir.join("city_1_0_0.scene");
    let mut scene = Scene::new();
    create_entity(&mut scene, "Pivot", None);
    rusty_edit::save_to_file(&scene, &piece.to_string_lossy()).unwrap();
    assert_eq!(bake(&dir), Ok(1));
    assert_eq!(listed(&dir), [Some("city_0_0_0.scene.hlod".into()), None]);
    assert!(!dir.join("city_1_0_0.scene.hlod").exists());
}

#[test]
fn an_earlier_cut_s_files_go_and_other_worlds_stay() {
    let dir = world("recut");
    for name in [
        "city_7_-2_0.scene.hlod",
        "city_1_0_0_0.scene.hlod",
        "town_0_0_0.scene.hlod",
        "city_old.scene.hlod",
    ] {
        std::fs::write(dir.join(name), "stale").unwrap();
    }
    bake(&dir).unwrap();
    assert!(!dir.join("city_7_-2_0.scene.hlod").exists());
    for kept in [
        "city_1_0_0_0.scene.hlod",
        "town_0_0_0.scene.hlod",
        "city_old.scene.hlod",
    ] {
        assert!(dir.join(kept).is_file(), "{kept}");
    }
}

#[test]
fn a_piece_that_cannot_be_read_leaves_the_world_as_it_was() {
    let dir = world("broken");
    std::fs::write(dir.join("city_1_0_0.scene"), "{ not a scene").unwrap();
    std::fs::write(dir.join("city_9_0_0.scene.hlod"), "stale").unwrap();
    let before = files(&dir);
    let why = bake(&dir).unwrap_err();
    assert!(why.contains("piece 1 (city_1_0_0.scene)"), "{why}");
    assert_eq!(files(&dir), before);
}

#[test]
fn a_world_with_nothing_static_is_said_to_have_no_stand_in() {
    let dir = world("moving");
    for name in ["city_0_0_0.scene", "city_1_0_0.scene"] {
        let piece = dir.join(name).to_string_lossy().into_owned();
        let mut scene = Scene::new();
        create_entity(&mut scene, "Crate", Some(Primitive::Box));
        rusty_edit::save_to_file(&scene, &piece).unwrap();
    }
    rusty_logging::init_for_tests();
    let console = Default::default();
    rusty_logging::forward(&console);
    assert_eq!(bake(&dir), Ok(0));
    let said = rusty_logging::forward(&console).join("\n");
    assert!(said.contains("Scene.SetStatic"), "{said}");
}
