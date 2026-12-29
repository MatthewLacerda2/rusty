//! The ambient a new scene starts with: its sky (`Skybox`), tinted bright enough to read
//! faces without probes, and the same from a scene file that names none of the fields.

use crate::temp::path as tmp;
use rusty::scene::{AmbientMode, Scene, DEFAULT_AMBIENT_COLOR, DEFAULT_AMBIENT_INTENSITY};

#[test]
fn fresh_scene_uses_brightened_ambient_defaults() {
    let scene = Scene::new();
    assert_eq!(scene.ambient.mode, AmbientMode::Skybox);
    assert_eq!(scene.ambient_color, DEFAULT_AMBIENT_COLOR);
    assert_eq!(scene.ambient_intensity, DEFAULT_AMBIENT_INTENSITY);
    // The brightened default must be a visible, blue-leaning sky tint — not the old
    // near-black (0.03,0.03,0.045)*0.24 — so faces differ without a probe/light.
    assert!(
        scene.ambient_color.z > scene.ambient_color.x,
        "sky is blue-ish"
    );
    assert!(
        scene.ambient_color.min_element() > 0.1 && scene.ambient_intensity > 0.4,
        "ambient is bright enough to read surfaces"
    );
}

#[test]
fn a_scene_without_ambient_loads_with_defaults() {
    // A minimal document that omits the ambient fields entirely. serde fills them
    // from the engine's single source of truth, matching a freshly created scene.
    let minimal = r#"{
        "entities": [],
        "next_entity_id": 1,
        "selected_entity_id": null
    }"#;
    let path = tmp("rusty_minimal_ambient.scene");
    std::fs::write(&path, minimal).unwrap();

    let mut loaded = Scene::new();
    loaded.ambient.mode = AmbientMode::Color;
    rusty::edit::load_from_file(&mut loaded, &path).unwrap();
    assert_eq!(loaded.ambient.mode, AmbientMode::Skybox);
    assert_eq!(loaded.ambient_color, DEFAULT_AMBIENT_COLOR);
    assert_eq!(loaded.ambient_intensity, DEFAULT_AMBIENT_INTENSITY);
}

#[test]
fn ambient_survives_round_trip() {
    let mut scene = Scene::new();
    scene.ambient_color = glam::Vec3::new(0.1, 0.2, 0.3);
    scene.ambient_intensity = 0.7;
    let path = tmp("rusty_ambient_roundtrip.scene");
    rusty::edit::save_to_file(&scene, &path).unwrap();

    let mut loaded = Scene::new();
    rusty::edit::load_from_file(&mut loaded, &path).unwrap();
    assert_eq!(loaded.ambient_color, glam::Vec3::new(0.1, 0.2, 0.3));
    assert_eq!(loaded.ambient_intensity, 0.7);
}

#[test]
fn lighting_reports_skybox_in_a_new_scene() -> mlua::Result<()> {
    let scene = std::rc::Rc::new(std::cell::RefCell::new(Scene::new()));
    let lua = mlua::Lua::new();
    rusty::script::api::lighting::register(&lua, rusty::script::api::bind(&lua, &scene)).unwrap();
    let mode: String = lua.load("return Lighting.GetAmbientMode()").eval()?;
    assert_eq!(mode, "Skybox");
    Ok(())
}
