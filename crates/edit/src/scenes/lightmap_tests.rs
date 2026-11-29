//! The first scene's lightmaps, saved beside other loaded scenes: only its members' ids reach
//! its file, under the file's own ids.

use super::save_all;
use super::tests::{files, open};
use rusty_scene::lighting::lightmap_set::{LightmapEntry, LightmapSet};
use rusty_scene::read_scene_file;

#[test]
fn the_first_scenes_lightmaps_hold_only_its_members_under_its_file_ids() {
    let dir = rusty_test_support::temp::dir();
    let (base, level) = files(&dir);
    let mut scene = open(&base, &level);
    let door = scene.world.find_by_name("Door").unwrap();
    let lamp = scene.add_entity("Lamp".into());
    // The base's part holds a page, the level's none, as a join leaves them.
    let mut own = LightmapSet::default();
    own.pages.push("base.ktx2".into());
    own.insert(LightmapEntry {
        entity: lamp,
        page: 0,
        scale_offset: [1.0, 1.0, 0.0, 0.0],
    });
    own.lights.extend([door, lamp]);
    let level_handle = scene.loaded.handles()[1];
    let parts = vec![(0, own), (level_handle, LightmapSet::default())];
    scene.lightmaps = LightmapSet::joined(parts).into();
    save_all(&scene, Some(&base)).unwrap();
    let saved = read_scene_file(&base).unwrap().lightmaps;
    let file_lamp = read_scene_file(&base).unwrap().entities;
    let file_lamp = file_lamp.iter().find(|e| e.name == "Lamp").unwrap().id;
    let entries: Vec<u32> = saved.entries().map(|e| e.entity).collect();
    assert_eq!(entries, [file_lamp], "the lamp's entry, under its file id");
    let lights: Vec<u32> = saved.lights.iter().copied().collect();
    assert_eq!(
        lights,
        [file_lamp],
        "the level's door is no light of the base's file"
    );
}

/// A scene baked alone: a shadowed `Mixed` lamp at `x` on channel 0 and a floor on its page.
fn baked_alone(dir: &std::path::Path, name: &str, x: f32) -> String {
    use rusty_components::{LightComponent, LightMode, LightType};
    let mut scene = rusty_scene::Scene::new();
    let lamp = scene.add_entity("Lamp".into());
    if let Some(mut t) = scene.world.transform_mut(lamp) {
        t.position = glam::Vec3::X * x;
    }
    let light = LightComponent {
        light_type: LightType::Point,
        mode: LightMode::Mixed,
        cast_shadows: true,
        range: 5.0,
        ..rusty_scene::create::default_light()
    };
    scene.world.set_light(lamp, Some(light));
    let floor = scene.add_entity("Floor".into());
    scene.lightmaps.pages.push(format!("{name}.ktx2"));
    scene.lightmaps.masks.push(format!("{name}_mask.ktx2"));
    scene.lightmaps.channels.insert(lamp, 0);
    scene.lightmaps.insert(LightmapEntry {
        entity: floor,
        page: 0,
        scale_offset: [1.0, 1.0, 0.0, 0.0],
    });
    let path = dir
        .join(format!("{name}.scene"))
        .to_string_lossy()
        .into_owned();
    crate::save_to_file(&scene, &path).unwrap();
    path
}

#[test]
fn a_load_time_shadowmask_clash_never_changes_the_later_scenes_file() {
    use rusty_scene::lighting::MixedLightingMode;
    let dir = rusty_test_support::temp::dir();
    let (a, b) = (baked_alone(&dir, "a", 0.0), baked_alone(&dir, "b", 3.0));
    let scene = open(&a, &b);
    let lamps = scene.world.ids_with_light();
    let later = *lamps.iter().max().unwrap();
    assert_eq!(
        scene.lightmaps.mask_channel(later),
        None,
        "drawn live this run"
    );
    save_all(&scene, Some(&a)).unwrap();
    let file = read_scene_file(&b).unwrap();
    let lamp = file.entities.iter().find(|e| e.name == "Lamp").unwrap().id;
    assert_eq!(
        file.lightmaps.channels.get(&lamp),
        Some(&0),
        "b's file keeps it"
    );
    let mut alone = rusty_scene::Scene::new();
    crate::load_from_file(&mut alone, &b).unwrap();
    alone.lighting_settings.mixed_lighting_mode = MixedLightingMode::Shadowmask;
    let lamp = alone.world.find_by_name("Lamp").unwrap();
    assert_eq!(
        alone.mask_channel(lamp),
        Some(0),
        "b alone draws it shadowmasked"
    );
}
