use std::path::Path;

use glam::Vec3;

use super::{hold, stale_scenes, ALLOW_STALE};
use rusty_scene::lighting::lightmap_set::LightmapEntry;
use rusty_scene::lighting::out_of_date::BakedInputs;
use rusty_scene::Scene;

/// `name` under `assets/scenes/`: one static wall, recorded as baked when `baked`.
fn scene(root: &Path, name: &str, baked: bool, edit: impl Fn(&mut Scene)) {
    let mut scene = Scene::new();
    let wall = rusty_scene::test_levels::block(&mut scene, "Wall", Vec3::ZERO, Vec3::ONE);
    if baked {
        scene.lightmaps.inputs = BakedInputs::of(&scene, &scene.lighting_settings.lightmaps);
        scene.lightmaps.insert(LightmapEntry {
            entity: wall,
            page: 0,
            scale_offset: [1.0, 1.0, 0.0, 0.0],
        });
    }
    edit(&mut scene);
    let path = root.join("assets/scenes").join(name);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    rusty_edit::save_to_file(&scene, &path.to_string_lossy()).unwrap();
}

#[test]
fn an_unbaked_or_stale_scene_is_named_and_a_matching_one_is_not() {
    let root = rusty_test_support::temp::dir();
    scene(&root, "fresh.scene", true, |_| {});
    scene(&root, "unbaked.scene", false, |_| {});
    scene(&root, "stale.scene", true, |s| {
        s.lighting_settings.lightmaps.texels_per_unit = 12.0;
    });
    let lines = stale_scenes(&root);
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(lines[0].starts_with("assets/scenes/stale.scene: lighting is out of date"));
    assert!(lines[0].contains("texelsPerUnit 8 → 12"), "{}", lines[0]);
    assert!(lines[1].starts_with("assets/scenes/unbaked.scene: no recorded lightmap bake"));
}

#[test]
fn a_scene_without_static_meshes_needs_no_bake_and_a_broken_one_is_named() {
    let root = rusty_test_support::temp::dir();
    let mut empty = Scene::new();
    empty.add_entity("Player".to_string());
    std::fs::create_dir_all(root.join("assets/scenes")).unwrap();
    let path = root.join("assets/scenes/menu.scene");
    rusty_edit::save_to_file(&empty, &path.to_string_lossy()).unwrap();
    assert!(stale_scenes(&root).is_empty());
    std::fs::write(root.join("assets/scenes/broken.scene"), "{ truncated").unwrap();
    let lines = stale_scenes(&root);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].starts_with("assets/scenes/broken.scene: cannot be checked"));
}

#[test]
fn a_stale_scene_fails_the_export_unless_it_is_allowed() {
    let root = rusty_test_support::temp::dir();
    scene(&root, "unbaked.scene", false, |_| {});
    let err = hold(&root, false).unwrap_err();
    assert!(
        err.contains("unbaked.scene") && err.contains(ALLOW_STALE),
        "{err}"
    );
    assert!(hold(&root, true).is_ok(), "the override ships it");
}
