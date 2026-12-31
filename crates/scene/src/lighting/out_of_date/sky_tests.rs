//! What a sky's light adds to the environment a bake records.

use super::prints::scene_inputs;
use crate::{AmbientMode, Scene};
use rusty_test_support::panorama;

/// The environment as hashed from the sky's settings alone: what an earlier bake recorded.
fn settings_alone(scene: &Scene) -> u64 {
    let (color, intensity) = (scene.ambient_color, scene.ambient_intensity);
    let (path, sky) = (&scene.skybox_path, &scene.sky);
    let text = format!("Skybox {color:?} {intensity:?} {path:?} {sky:?}");
    rusty_core::hash::content(text.as_bytes())
}

#[test]
fn only_an_8_bit_panorama_puts_an_earlier_bake_out_of_date() {
    let grey = panorama::fixture("recorded.png", [128; 3], [128; 3], 0);
    let hdr = panorama::spot("recorded.hdr", 2.0, 4);
    for (path, stale) in [(grey.as_str(), true), (hdr.as_str(), false), ("", false)] {
        let mut scene = Scene::new();
        scene.ambient.mode = AmbientMode::Skybox;
        scene.skybox_path = path.to_string();
        let now = scene_inputs(&scene, &Default::default()).environment;
        assert_eq!(now != settings_alone(&scene), stale, "{path}");
    }
}
