//! The out-of-date state of a scene loaded but not active, after a joint bake: its rows are
//! judged in the set, its settings and environment when it is active or alone, and the export
//! names only the file whose own inputs moved.

use std::path::{Path, PathBuf};

use glam::Vec3;

use super::record_tests::{alone, bake_together, files_in};
use super::tests::lamp;
use crate::export::lighting::stale_scenes;
use rusty_components::{LightComponent, LightMode, LightType, ReceiveGi};
use rusty_edit::authoring::default_light;
use rusty_edit::load_from_file;
use rusty_edit::scenes::{load_additive, save_all};
use rusty_scene::lighting::out_of_date::ChangeKind;
use rusty_scene::runtime::membership::Member;
use rusty_scene::Scene;

/// A project whose `level.scene` holds an Ambient light (`Sky`) and a baked lamp, baked
/// jointly with `hub.scene` active: the set as the bake left it, and the two paths.
fn baked_set(name: &str) -> (PathBuf, Scene, String, String) {
    let root = rusty_test_support::temp::dir().join(format!("rusty_lightmap_life_{name}"));
    let dir = root.join("assets/scenes");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&dir).unwrap();
    let (hub, level) = files_in(&dir, ReceiveGi::Lightmaps, |b| {
        let sky = b.add_entity("Sky".to_string());
        let light = LightComponent {
            light_type: LightType::Ambient,
            color: Vec3::new(0.1, 0.3, 0.9),
            ..default_light()
        };
        b.world.set_light(sky, Some(light));
        lamp(b, Vec3::new(0.0, 2.0, 1.0), LightMode::Baked);
    });
    let scene = bake_together(&hub, &level);
    (root, scene, hub, level)
}

fn kinds(scene: &Scene) -> Vec<ChangeKind> {
    let stale = scene.lighting_out_of_date();
    stale.changes.iter().map(|c| c.kind).collect()
}

fn named(scene: &Scene, name: &str) -> u32 {
    scene.world.find_by_name(name).unwrap()
}

/// The one line the export names, which must be `level.scene`'s.
fn only_level_refused(root: &Path) -> String {
    let lines = stale_scenes(root);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(
        lines[0].starts_with("assets/scenes/level.scene"),
        "{lines:?}"
    );
    lines[0].clone()
}

#[test]
fn a_mesh_or_light_edit_in_the_scene_not_active_reports_in_the_set_and_fails_its_export() {
    let (root, mut scene, hub, _) = baked_set("rows");
    let floor = named(&scene, "Floor");
    scene.world.transform_mut(floor).unwrap().position.x += 1.0;
    let level = Some(Member::Scene(scene.loaded.handles().get(1).copied()));
    let mut lamps = scene.world.ids_with_light().into_iter();
    let in_level = |&id: &u32| {
        scene.world.name(id).is_some_and(|n| *n == "Lamp") && scene.member_of(id) == level
    };
    let lamp = lamps.find(in_level).unwrap();
    scene.world.light_mut(lamp).unwrap().intensity *= 2.0;
    let both = [ChangeKind::Mesh, ChangeKind::Light];
    assert_eq!(kinds(&scene), both, "both rows count in the set");
    save_all(&scene, Some(&hub)).unwrap();
    let line = only_level_refused(&root);
    assert!(line.contains("mesh") && line.contains("light"), "{line}");
}

#[test]
fn the_ambient_light_of_the_scene_not_active_counts_once_it_is_active_or_alone() {
    let (root, mut scene, hub, level) = baked_set("ambient");
    let sky = named(&scene, "Sky");
    scene.world.light_mut(sky).unwrap().color = Vec3::new(0.8, 0.8, 0.1);
    let stale = scene.lighting_out_of_date();
    assert!(
        stale.is_empty(),
        "not the active scene's input: {}",
        stale.summary()
    );
    save_all(&scene, Some(&hub)).unwrap();
    assert!(
        alone(&hub).lighting_out_of_date().is_empty(),
        "the hub ships"
    );
    assert_eq!(kinds(&alone(&level)), [ChangeKind::Environment]);
    let handle = scene.loaded.handle_of(&level).unwrap();
    scene.set_active_scene(handle);
    assert_eq!(
        kinds(&scene),
        [ChangeKind::Environment],
        "active, it is its input"
    );
    only_level_refused(&root);
}

/// Reopening a jointly baked pair joins the two saved sets and picks the active scene's record.
#[test]
fn a_joint_bake_reopened_together_reads_up_to_date_and_reports_an_edit_in_either_scene() {
    let (_root, baked, hub, level) = baked_set("reload");
    save_all(&baked, Some(&hub)).unwrap();
    let mut scene = Scene::new();
    load_from_file(&mut scene, &hub).unwrap();
    load_additive(&mut scene, Some(hub.clone()), &level).unwrap();
    let stale = scene.lighting_out_of_date();
    assert!(stale.is_empty(), "reopened: {}", stale.summary());
    let floor = named(&scene, "Floor");
    scene.world.transform_mut(floor).unwrap().position.x += 1.0;
    assert_eq!(kinds(&scene), [ChangeKind::Mesh], "the level's floor moved");
    scene.world.transform_mut(floor).unwrap().position.x -= 1.0;
    let handle = scene.loaded.handle_of(&level).unwrap();
    scene.set_active_scene(handle);
    let stale = scene.lighting_out_of_date();
    assert!(stale.is_empty(), "level active: {}", stale.summary());
}
