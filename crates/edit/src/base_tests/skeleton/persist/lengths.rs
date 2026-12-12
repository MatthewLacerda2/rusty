//! Bone lengths through a save and load, a prefab, Play/Stop and Undo: the factors and the
//! lengthened rest they give come back alike.

use glam::Vec3;

use super::super::fixture::{hero, reload, reload_json, warnings_of};
use crate::prefab::instantiate_prefab_linked;
use crate::serialize::to_scene_data;
use crate::{read_prefab_file, save_prefab, SceneSnapshot};
use rusty_scene::Scene;

fn tip(scene: &Scene, hero: u32) -> Vec3 {
    let joint1 = scene
        .find_bone(hero, "Joint1")
        .expect("the skeleton is built");
    scene.world.transform(joint1).expect("a bone").position
}

fn factor(scene: &Scene, hero: u32) -> Option<f32> {
    scene
        .world
        .animator(hero)
        .map(|a| a.bone_lengths.get("Joint0"))
}

fn long_hero(tag: &str) -> (Scene, u32, Vec3) {
    let mut scene = Scene::new();
    let hero = hero(&mut scene, tag);
    let rest = tip(&scene, hero);
    scene
        .set_bone_length(hero, "Joint0", 1.5)
        .expect("a bone of the rig");
    assert_eq!(
        tip(&scene, hero),
        rest * 1.5,
        "the rest shows the length at once"
    );
    (scene, hero, rest)
}

#[test]
fn a_scene_round_trips_the_factors_and_the_rest_they_give() {
    let (scene, _, rest) = long_hero("lengths_roundtrip");
    let loaded = reload(&scene);
    let hero = loaded.find_entity_by_name("Hero").expect("the hero loads");
    assert_eq!(factor(&loaded, hero), Some(1.5));
    assert_eq!(tip(&loaded, hero), rest * 1.5);
    let again = serde_json::to_string(&to_scene_data(&loaded)).expect("it saves");
    let twice = serde_json::to_string(&to_scene_data(&reload_json(&again))).expect("it saves");
    assert_eq!(again, twice, "a load and save changes nothing");
}

#[test]
fn a_factor_for_a_bone_the_model_dropped_is_warned_of_and_dropped() {
    let (scene, _, _) = long_hero("lengths_vanished");
    let json = serde_json::to_string(&to_scene_data(&scene)).expect("it saves");
    let json = json.replace(r#""bone_lengths":{"Joint0""#, r#""bone_lengths":{"Gone""#);
    let warned = warnings_of(|| drop(reload_json(&json)));
    let says = |w: &String| w.contains("bone 'Gone'") && w.contains("bone length was dropped");
    assert!(warned.iter().any(says), "{warned:?}");
    let loaded = reload_json(&json);
    let hero = loaded.find_entity_by_name("Hero").expect("the hero loads");
    let a = loaded.world.animator(hero).expect("an animator");
    assert!(a.bone_lengths.is_empty(), "{:?}", a.bone_lengths);
}

#[test]
fn a_prefab_keeps_its_factors() {
    let (author, hero, rest) = long_hero("lengths_prefab");
    let path = rusty_test_support::temp::dir().join("rusty_2714_lengths.prefab");
    let path = path.to_string_lossy().into_owned();
    save_prefab(&author, hero, &path).expect("it saves");
    let prefab = read_prefab_file(&path).expect("it reads");
    let mut scene = Scene::new();
    let a = instantiate_prefab_linked(&mut scene, &prefab, None, &path);
    let b = instantiate_prefab_linked(&mut scene, &prefab, None, &path);
    scene
        .set_bone_length(b, "Joint0", 0.5)
        .expect("a bone of the rig");
    assert_eq!((factor(&scene, a), tip(&scene, a)), (Some(1.5), rest * 1.5));
    assert_eq!((factor(&scene, b), tip(&scene, b)), (Some(0.5), rest * 0.5));
}

#[test]
fn play_and_stop_restore_the_edit_mode_lengths() {
    let (mut scene, hero, rest) = long_hero("lengths_play");
    let snapshot = SceneSnapshot::capture(&scene);
    scene
        .set_bone_length(hero, "Joint0", 2.0)
        .expect("a bone of the rig");
    snapshot.restore(&mut scene);
    let hero = scene.find_entity_by_name("Hero").expect("the hero is back");
    assert_eq!(
        (factor(&scene, hero), tip(&scene, hero)),
        (Some(1.5), rest * 1.5)
    );
}

#[test]
fn undo_puts_back_the_factor_and_the_rest() {
    let (mut scene, hero, rest) = long_hero("lengths_undo");
    scene.begin_edits();
    scene
        .set_bone_length(hero, "Joint0", 1.0)
        .expect("a bone of the rig");
    assert!(scene.commit_edits(Some("Bone length")));
    assert_eq!((factor(&scene, hero), tip(&scene, hero)), (Some(1.0), rest));
    scene.undo();
    assert_eq!(
        (factor(&scene, hero), tip(&scene, hero)),
        (Some(1.5), rest * 1.5)
    );
}
