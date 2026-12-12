//! A backup of a baked scene carries the lightmaps a save of the same document writes, so the
//! restored backup reads `Lighting.IsOutOfDate()` as the saved file does.

use std::path::Path;

use glam::Vec3;

use super::super::bake_scene_lightmaps;
use super::super::tests::{quick, scene_path};
use super::record_tests::{bake_together, files_in};
use super::tests::{add, lamp};
use rusty_components::{LightMode, ReceiveGi};
use rusty_edit::authoring::Primitive;
use rusty_edit::backups::{write_data, Gather};
use rusty_edit::scenes::save_all;
use rusty_edit::{load_from_file, save_to_file};
use rusty_scene::{read_scene_file, Scene};

#[test]
fn a_lone_scene_s_backup_holds_the_lightmaps_its_save_writes_and_restores_up_to_date() {
    let path = scene_path("backup_lone");
    let mut scene = Scene::new();
    lamp(&mut scene, Vec3::Y * 3.0, LightMode::Baked);
    add(&mut scene, "Floor", Primitive::Plane, Vec3::ZERO, Vec3::ONE);
    scene.lighting_settings.lightmaps = quick();
    bake_scene_lightmaps(&mut scene, Some(&path), &quick()).unwrap();
    // A deleted mesh's entry is still in the World's set; neither writer keeps it.
    let gone = add(
        &mut scene,
        "Gone",
        Primitive::Plane,
        Vec3::X * 9.0,
        Vec3::ONE,
    );
    let entry = scene.lightmaps.entries().next().unwrap().clone();
    scene
        .lightmaps
        .insert(rusty_scene::lighting::lightmap_set::LightmapEntry {
            entity: gone,
            ..entry
        });
    scene.destroy_entity(gone);
    save_to_file(&scene, &path).unwrap();
    let pending = Gather::default().unsaved(&scene, None).remove(0);
    let backup = pending.finish();
    let saved = read_scene_file(&path).unwrap();
    assert!(saved.lightmaps.has_record() && !saved.lightmaps.pages.is_empty());
    assert_eq!(
        backup.lightmaps, saved.lightmaps,
        "the backup's set is the save's"
    );
    let dir = Path::new(&path).parent().unwrap().join("backups");
    let file = write_data(&dir, None, &backup, 1).unwrap();
    let reopened = |path: &str| {
        let mut scene = Scene::new();
        load_from_file(&mut scene, path).unwrap();
        scene.lighting_out_of_date().summary()
    };
    let restored = reopened(&file.to_string_lossy());
    assert_eq!(
        restored,
        reopened(&path),
        "the backup reads as the saved file"
    );
    assert!(restored.is_empty(), "both up to date: {restored}");
}

#[test]
fn an_edited_member_s_backup_holds_the_lightmaps_save_all_writes_to_its_file() {
    let dir = Path::new(&scene_path("backup_set"))
        .parent()
        .unwrap()
        .to_path_buf();
    let (hub, level) = files_in(&dir, ReceiveGi::Lightmaps, |_| {});
    let mut scene = bake_together(&hub, &level);
    save_all(&scene, Some(&hub)).unwrap();
    let floor = scene.world.find_by_name("Floor").unwrap();
    scene.world.set_name(floor, "Ground".into());
    let listed = Gather::default().unsaved(&scene, Some(&hub));
    let backup = listed
        .into_iter()
        .find(|p| p.scene.as_deref() == Some(&*level));
    let backup = backup.expect("the edited member is listed").finish();
    save_all(&scene, Some(&hub)).unwrap();
    let saved = read_scene_file(&level).unwrap();
    assert!(saved.lightmaps.has_record());
    assert_eq!(backup.lightmaps, saved.lightmaps);
}
