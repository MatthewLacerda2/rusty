//! A bake of scenes loaded together records, in each scene's file, what that file is checked
//! against when it is opened alone: its own settings and environment, its part even with no map.

use std::path::Path;

use glam::Vec3;

use super::super::bake_scene_lightmaps;
use super::super::tests::{quick, scene_path};
use super::tests::{add, lamp};
use rusty_components::{LightComponent, LightMode, LightType, ReceiveGi};
use rusty_edit::authoring::{default_light, Primitive};
use rusty_edit::scenes::load_additive;
use rusty_edit::{load_from_file, save_to_file};
use rusty_scene::lighting::settings::BakeSettings;
use rusty_scene::Scene;

/// What the hub bakes with: not the defaults the level keeps.
fn hub_settings() -> BakeSettings {
    BakeSettings {
        texels_per_unit: 3.0,
        ..quick()
    }
}

fn files(name: &str, level_gi: ReceiveGi) -> (String, String) {
    let dir = Path::new(&scene_path(name)).parent().unwrap().to_path_buf();
    files_in(&dir, level_gi, |_| {})
}

/// `hub.scene` (the active one: `hub_settings`, its own ambient colour, a lamp and a box),
/// `level.scene` (defaults, one floor taking `level_gi`, then `more`), both saved unbaked.
pub(super) fn files_in(
    dir: &Path,
    level_gi: ReceiveGi,
    more: impl Fn(&mut Scene),
) -> (String, String) {
    let path = |f: &str| dir.join(f).to_string_lossy().into_owned();
    let (hub, level) = (path("hub.scene"), path("level.scene"));
    let mut a = Scene::new();
    a.lighting_settings.lightmaps = hub_settings();
    a.ambient_color = Vec3::new(0.9, 0.2, 0.1);
    lamp(&mut a, Vec3::new(2.0, 2.0, 0.0), LightMode::Baked);
    add(
        &mut a,
        "Box",
        Primitive::Box,
        Vec3::new(4.0, 0.5, 0.0),
        Vec3::ONE,
    );
    save_to_file(&a, &hub).unwrap();
    let mut b = Scene::new();
    let floor = add(&mut b, "Floor", Primitive::Plane, Vec3::ZERO, Vec3::ONE);
    b.world.mesh_mut(floor).unwrap().receive_gi = level_gi;
    more(&mut b);
    save_to_file(&b, &level).unwrap();
    (hub, level)
}

/// The two loaded together, `hub` active, after the bake.
pub(super) fn bake_together(hub: &str, level: &str) -> Scene {
    let mut scene = Scene::new();
    load_from_file(&mut scene, hub).unwrap();
    load_additive(&mut scene, Some(hub.to_string()), level).unwrap();
    bake_scene_lightmaps(&mut scene, Some(hub), &hub_settings()).unwrap();
    let stale = scene.lighting_out_of_date();
    assert!(stale.is_empty(), "fresh in the set: {}", stale.summary());
    scene
}

pub(super) fn alone(path: &str) -> Scene {
    let mut scene = Scene::new();
    load_from_file(&mut scene, path).unwrap();
    scene
}

#[test]
fn each_scene_of_a_joint_bake_reads_up_to_date_alone_against_its_own_settings() {
    let (hub, level) = files("own_settings", ReceiveGi::Lightmaps);
    let _ = bake_together(&hub, &level);
    for path in [&hub, &level] {
        let scene = alone(path);
        assert!(scene.lightmaps.has_record(), "{path} keeps its record");
        let stale = scene.lighting_out_of_date();
        assert!(stale.is_empty(), "{path}: {}", stale.summary());
    }
    let mut edited = alone(&level);
    edited.lighting_settings.lightmaps.texels_per_unit = 5.0;
    let summary = edited.lighting_out_of_date().summary();
    assert_eq!(
        summary, "texelsPerUnit 8 → 5",
        "its own setting still counts"
    );
}

#[test]
fn a_scene_the_joint_bake_gave_no_map_keeps_its_record() {
    let (hub, level) = files("probe_lit", ReceiveGi::LightProbes);
    let _ = bake_together(&hub, &level);
    let scene = alone(&level);
    assert!(
        scene.lightmaps.pages.is_empty(),
        "a probe-lit floor takes no map"
    );
    assert!(scene.lightmaps.has_record(), "but the bake is recorded");
    assert!(scene.lighting_out_of_date().is_empty());
}

/// An Ambient light is only its own scene's input.
#[test]
fn an_ambient_light_in_the_other_scene_leaves_the_active_one_up_to_date_alone() {
    let root = rusty_test_support::temp::dir().join("rusty_lightmap_ambient_elsewhere");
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
    });
    let _ = bake_together(&hub, &level);
    for path in [&hub, &level] {
        let stale = alone(path).lighting_out_of_date();
        assert!(stale.is_empty(), "{path}: {}", stale.summary());
    }
    let lines = crate::export::lighting::stale_scenes(&root);
    assert!(lines.is_empty(), "the export ships both: {lines:?}");
}
