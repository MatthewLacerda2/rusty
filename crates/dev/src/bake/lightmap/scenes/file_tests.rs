//! An edit-mode bake of scenes loaded together writes each scene's file with its new pages, so
//! a file opened alone afterwards names pages that exist; during Play it is refused.

use std::path::Path;

use glam::Vec3;

use super::super::bake_scene_lightmaps;
use super::super::tests::{quick, scene_path};
use super::tests::{add, lamp};
use rusty_components::LightMode;
use rusty_edit::authoring::Primitive;
use rusty_edit::scenes::load_additive;
use rusty_edit::{has_unsaved_edits, load_from_file, save_to_file};
use rusty_scene::{read_scene_file, Scene};

/// `b.scene`, a lit floor baked alone and saved; `a.scene`, a lamp and a box beside it.
fn files(name: &str) -> (String, String) {
    let level = scene_path(name);
    let dir = Path::new(&level).parent().unwrap();
    let path = |f: &str| dir.join(f).to_string_lossy().into_owned();
    let (a, b) = (path("a.scene"), path("b.scene"));
    let mut piece = Scene::new();
    lamp(&mut piece, Vec3::Y * 3.0, LightMode::Baked);
    add(&mut piece, "Floor", Primitive::Plane, Vec3::ZERO, Vec3::ONE);
    save_to_file(&piece, &b).unwrap();
    bake_scene_lightmaps(&mut piece, Some(&b), &quick()).unwrap();
    save_to_file(&piece, &b).unwrap();
    let mut next = Scene::new();
    lamp(&mut next, Vec3::new(2.0, 2.0, 0.0), LightMode::Baked);
    let at = Vec3::new(4.0, 0.5, 0.0);
    add(&mut next, "Box", Primitive::Box, at, Vec3::ONE);
    save_to_file(&next, &a).unwrap();
    (a, b)
}

fn together(a: &str, b: &str) -> Scene {
    let mut scene = Scene::new();
    load_from_file(&mut scene, a).unwrap();
    load_additive(&mut scene, Some(a.to_string()), b).unwrap();
    scene
}

fn on_disk(pages: &[String]) -> bool {
    !pages.is_empty() && pages.iter().all(|p| Path::new(p).is_file())
}

#[test]
fn an_edit_mode_bake_of_two_scenes_leaves_each_file_naming_its_new_pages() {
    let (a, b) = files("files");
    let old = read_scene_file(&b).unwrap().lightmaps.pages;
    assert!(on_disk(&old), "{old:?}");
    let mut scene = together(&a, &b);
    assert!(!has_unsaved_edits(&scene, &b), "before");
    bake_scene_lightmaps(&mut scene, Some(&a), &quick()).unwrap();
    assert!(
        old.iter().all(|p| !Path::new(p).exists()),
        "b's old pages go"
    );
    assert!(
        !has_unsaved_edits(&scene, &b),
        "b's file holds what it shows"
    );
    let mut alone = Scene::new();
    load_from_file(&mut alone, &b).unwrap();
    let floor = alone.world.find_by_name("Floor").unwrap();
    let entry = alone
        .lightmaps
        .get(floor)
        .expect("b's floor keeps its lightmap");
    let pages = &alone.lightmaps.pages;
    assert!(on_disk(pages), "{pages:?}");
    assert!((entry.page as usize) < pages.len());
    assert_ne!(*pages, old, "the joint bake's pages, a's lamp on b's floor");
    let a_file = read_scene_file(&a).unwrap().lightmaps;
    assert!(on_disk(&a_file.pages), "a's file names its own: {a_file:?}");
}

#[test]
fn a_bake_of_two_scenes_during_play_is_refused_and_touches_no_page() {
    let (a, b) = files("play");
    let old = read_scene_file(&b).unwrap().lightmaps.pages;
    let mut scene = together(&a, &b);
    scene.set_playing(true);
    let refused = bake_scene_lightmaps(&mut scene, Some(&a), &quick()).unwrap_err();
    assert!(refused.contains("edit mode"), "{refused}");
    assert!(on_disk(&old), "b's pages stay: {old:?}");
}
