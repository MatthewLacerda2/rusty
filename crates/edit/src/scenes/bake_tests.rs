//! The one scene left in a loaded set bakes under its file's ids; a bake whose files hold no
//! entity id runs on a lone additive scene, and a never-saved one is told to save first.

use super::super::tests::{files, open};
use super::super::{add_empty, save_all, unload};
use super::{refuse_several_for_bake, refuse_several_loaded, save_occlusion};
use crate::{has_unsaved_edits, save_lighting, LightingSave};
use glam::{UVec3, Vec3};
use rusty_scene::lighting::lightmap_set::LightmapEntry;
use rusty_scene::lighting::occlusion::{BakedObject, Grid, OcclusionData};
use rusty_scene::{read_scene_file, Scene};

/// Base and level loaded, Lamp and Crate made in the base after the join, saved, the level
/// unloaded: the base is the one scene left, its new entities' World ids past its file's.
fn base_left(dir: &std::path::Path) -> (Scene, String, [u32; 2]) {
    let (base, level) = files(dir);
    let mut scene = open(&base, &level);
    let made = ["Lamp", "Crate"].map(|name| scene.add_entity(name.into()));
    save_all(&scene, Some(&base)).unwrap();
    let level_handle = scene.loaded.handle_of(&level).unwrap();
    unload(&mut scene, level_handle).unwrap();
    assert_eq!(scene.loaded.handles().len(), 1, "the base is left");
    (scene, base, made)
}

fn file_ids(path: &str) -> [u32; 2] {
    let saved = read_scene_file(path).unwrap().entities;
    ["Lamp", "Crate"].map(|name| saved.iter().find(|e| e.name == name).unwrap().id)
}

#[test]
fn generate_lighting_writes_the_one_scene_left_under_its_file_ids() {
    let dir = rusty_test_support::temp::dir();
    let (mut scene, base, made) = base_left(&dir);
    for entity in made {
        let scale_offset = [1.0, 1.0, 0.0, 0.0];
        let entry = LightmapEntry {
            entity,
            page: 0,
            scale_offset,
        };
        scene.lightmaps.insert(entry);
    }
    assert_eq!(save_lighting(&scene, &base), Ok(LightingSave::Written));
    let file = file_ids(&base);
    assert_ne!(file, made, "the join moved the World's ids past the file's");
    let saved = read_scene_file(&base).unwrap().lightmaps;
    let mut entries: Vec<u32> = saved.entries().map(|e| e.entity).collect();
    entries.sort_unstable();
    let mut want = file.to_vec();
    want.sort_unstable();
    assert_eq!(
        entries, want,
        "the Lamp's and the Crate's entries, file ids"
    );
    assert!(!has_unsaved_edits(&scene, &base), "the bake reads as saved");
}

#[test]
fn bake_occlusion_writes_the_one_scene_left_under_its_file_ids() {
    let dir = rusty_test_support::temp::dir();
    let (mut scene, base, made) = base_left(&dir);
    let grid = Grid {
        origin: Vec3::ZERO,
        cell: 1.0,
        dims: UVec3::new(1, 1, 1),
    };
    let object = |entity: u32| BakedObject {
        entity,
        fingerprint: u64::from(entity),
        occluder: false,
    };
    let objects = made.map(object).to_vec();
    let pvs = OcclusionData::new(grid, objects, vec![0b11], vec![0]).unwrap();
    scene.put_baked_occlusion(Some(pvs));
    save_occlusion(&scene, &base).unwrap();
    let mut alone = Scene::new();
    crate::load_from_file(&mut alone, &base).unwrap();
    let read = alone.occlusion.as_deref().expect("the base's PVS");
    let mut objects: Vec<u32> = read.objects.iter().map(|o| o.entity).collect();
    objects.sort_unstable();
    let mut want = file_ids(&base).to_vec();
    want.sort_unstable();
    assert_eq!(objects, want, "the Lamp's and the Crate's rows, file ids");
}

#[test]
fn a_lone_additive_scene_bakes_what_holds_no_entity_id_and_a_new_one_is_told_to_save() {
    let dir = rusty_test_support::temp::dir();
    let (base, level) = files(&dir);
    let mut scene = open(&base, &level);
    let fresh = rusty_core::paths::to_slash(&dir.join("fresh.scene"));
    add_empty(&mut scene, Some(base.clone()), fresh.clone());
    for path in [&base, &level] {
        let handle = scene.loaded.handle_of(path).unwrap();
        unload(&mut scene, handle).unwrap();
    }
    assert_eq!(refuse_several_loaded(&scene, "Navigation.Bake"), Ok(()));
    let refused = refuse_several_for_bake(&scene, "Generate Lighting").unwrap_err();
    assert!(refused.contains(&fresh), "{refused}");
    assert!(refused.contains("save it first"), "{refused}");
}

#[test]
fn unloading_drops_a_never_saved_unused_material_with_a_console_line() {
    let dir = rusty_test_support::temp::dir();
    let (base, level) = files(&dir);
    let mut scene = open(&base, &level);
    let level_handle = scene.loaded.handle_of(&level).unwrap();
    scene.set_active_scene(level_handle);
    let unused = rusty_components::MaterialAsset::default();
    scene.materials.insert("Scratch".into(), unused);
    let said = rusty_test_support::logs::during(|| {
        unload(&mut scene, level_handle).unwrap();
    });
    assert!(!scene.materials.contains_key("Scratch"));
    let line = said.iter().find(|l| l.contains("never saved"));
    assert!(line.is_some_and(|l| l.contains("Scratch")), "{said:?}");
}
