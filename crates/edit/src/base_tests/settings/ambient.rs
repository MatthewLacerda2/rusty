//! `rusty_scene::settings::ambient`: the ambient source through a save and load.

use glam::Vec3;

use crate::serialize::{apply_scene_data, to_scene_data};
use rusty_scene::settings::ambient::{AmbientMode, AmbientSettings};
use rusty_scene::{Scene, SceneData};

fn round_trip(scene: &Scene) -> Scene {
    let json = serde_json::to_string(&to_scene_data(scene)).unwrap();
    let mut back = Scene::new();
    apply_scene_data(&mut back, serde_json::from_str::<SceneData>(&json).unwrap());
    back
}

#[test]
fn the_default_stays_out_of_the_file_and_the_other_modes_save() {
    let scene = Scene::new();
    let json = serde_json::to_string(&to_scene_data(&scene)).unwrap();
    assert!(!json.contains("\"ambient\""), "{json}");
    assert_eq!(round_trip(&scene).ambient.mode, AmbientMode::Skybox);
    let mut scene = Scene::new();
    scene.ambient.mode = AmbientMode::Color;
    assert_eq!(round_trip(&scene).ambient.mode, AmbientMode::Color);
    scene.ambient.mode = AmbientMode::Gradient;
    scene.ambient.ground = Vec3::new(0.4, 0.2, 0.1);
    assert_eq!(round_trip(&scene).ambient, scene.ambient);
    let partial: AmbientSettings = serde_json::from_str(r#"{"mode":"Gradient"}"#).unwrap();
    assert_eq!(partial.sky, AmbientSettings::default().sky);
    let unnamed: AmbientSettings = serde_json::from_str("{}").unwrap();
    assert_eq!(unnamed.mode, AmbientMode::Skybox);
}
