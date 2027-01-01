use glam::Vec3;

use super::{apply, collider_inputs, floor_hash, hand_zones, load, path_of, read, save};
use crate::create::{create_entity, Primitive};
use crate::Scene;
use rusty_acoustics::{BakedFrom, SoundPaths};
use rusty_components::{ColliderComponent, PhysicsMaterial, SoundZoneComponent};

/// Three static boxes and a `SoundZone`, baked.
fn baked() -> (Scene, [u32; 3], u32) {
    let mut scene = Scene::new();
    let boxes = ["Wall", "Crate", "Floor"].map(|name| {
        let id = create_entity(&mut scene, name, Some(Primitive::Box));
        scene.world.set_static(id, true);
        id
    });
    let hall = scene.add_entity("Hall".to_string());
    let zone = Some(SoundZoneComponent::default());
    scene.world.set_sound_zone(hall, zone);
    let from = BakedFrom {
        floor: floor_hash(&scene.nav_settings),
        colliders: collider_inputs(&scene).1,
        hand_zones: hand_zones(&scene).iter().map(|z| z.input).collect(),
        ..BakedFrom::default()
    };
    scene.put_baked_sound_paths(Some(SoundPaths {
        from,
        ..SoundPaths::default()
    }));
    (scene, boxes, hall)
}

fn stand(scene: &mut Scene, id: u32, at: Vec3) {
    if let Some(mut t) = scene.world.transform_mut(id) {
        t.position = at;
    }
}

#[test]
fn a_change_since_the_bake_is_named_and_undoing_it_clears_it() {
    let (mut scene, [wall, crate_, floor], hall) = baked();
    assert_eq!(scene.sound_paths_out_of_date(), None);
    stand(&mut scene, wall, Vec3::X);
    let said = scene.sound_paths_out_of_date().unwrap();
    assert_eq!(said, "1 static collider moved: Wall");
    stand(&mut scene, wall, Vec3::ZERO);
    assert_eq!(scene.sound_paths_out_of_date(), None);
    scene.world.set_static(crate_, false);
    scene.world.set_static(floor, false);
    stand(&mut scene, hall, Vec3::Y);
    scene.nav_settings.agent_height += 1.0;
    let said = scene.sound_paths_out_of_date().unwrap();
    assert_eq!(
        said,
        "2 static colliders removed, 1 sound zone moved: Hall, navmesh settings changed"
    );
}

#[test]
fn another_sound_absorption_is_named_an_assets_too() {
    let (mut scene, [wall, ..], _) = baked();
    let take = |scene: &mut Scene, edit: &dyn Fn(&mut ColliderComponent)| {
        if let Some(mut c) = scene.world.collider_mut(wall) {
            edit(&mut c);
        }
        scene.sound_paths_out_of_date()
    };
    let named = Some("1 static collider changed sound_absorption: Wall".to_string());
    assert_eq!(take(&mut scene, &|c| c.material.friction = 0.9), None);
    let felt = |c: &mut ColliderComponent| c.material.sound_absorption = 0.6;
    assert_eq!(take(&mut scene, &felt), named);
    assert_eq!(take(&mut scene, &|c| c.material = Default::default()), None);
    let path = rusty_test_support::temp::lua_path("curtain.physmat");
    let curtain = PhysicsMaterial {
        sound_absorption: 0.6,
        ..Default::default()
    };
    crate::physics_material::write(&path, curtain).unwrap();
    let asset = |c: &mut ColliderComponent| c.material_asset = Some(path.clone());
    assert_eq!(take(&mut scene, &asset), named);
}

#[test]
fn what_blocks_no_route_is_not_read() {
    let (mut scene, [wall, crate_, _], _) = baked();
    let lamp = create_entity(&mut scene, "Lamp", Some(Primitive::Box));
    let zone = create_entity(&mut scene, "Trigger", Some(Primitive::Box));
    scene.world.set_static(zone, true);
    if let Some(mut c) = scene.world.collider_mut(zone) {
        c.is_trigger = true;
    }
    stand(&mut scene, lamp, Vec3::X);
    assert_eq!(
        scene.sound_paths_out_of_date(),
        None,
        "one moves, one is a trigger"
    );
    if let Some(mut c) = scene.world.collider_mut(crate_) {
        c.material.sound_blocking = 0.0;
    }
    let said = scene.sound_paths_out_of_date().unwrap();
    assert_eq!(said, "1 static collider removed", "it passes sound");
    if let Some(mut c) = scene.world.collider_mut(crate_) {
        c.material.sound_blocking = 1.0;
    }
    if let Some(mut c) = scene.world.collider_mut(wall) {
        c.active = false;
    }
    let said = scene.sound_paths_out_of_date().unwrap();
    assert_eq!(said, "1 static collider removed");
}

#[test]
fn the_file_comes_back_and_a_broken_one_is_refused_and_removed_by_the_next_save() {
    let dir = rusty_test_support::temp::dir().join("sound_paths");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("a.scene").to_string_lossy().into_owned();
    let (scene, ..) = baked();
    save(&scene, &path).unwrap();
    let mut back = Scene::new();
    load(&mut back, &path);
    assert_eq!(back.sound_paths, scene.sound_paths);

    let file = path_of(&path);
    let bytes = std::fs::read(&file).unwrap();
    std::fs::write(&file, &bytes[..bytes.len() - 1]).unwrap();
    let broken = read(&path);
    apply(&mut back, broken);
    assert_eq!(back.sound_paths, None);
    assert!(back.bake_files().not_used(&file).is_some());
    save(&back, &path).unwrap();
    assert!(!file.exists());
}
