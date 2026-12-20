//! An unlit material's hit (a light's own mesh) is its unlit colour, as it draws on screen: no
//! light and no reflection of the sky on top.

use super::{cube, reading};
use rusty_scene::Scene;

/// The cube, `base` and dielectric, made a light's own mesh by a light that adds nothing.
fn unlit(base: [f32; 3]) -> Scene {
    let mut s = cube((base, 0.0, 0.0), |_| {});
    let id = s.find_entity_by_name("Cube").unwrap();
    let light = rusty_scene::LightComponent {
        intensity: 0.0,
        ..rusty_scene::create::default_light()
    };
    s.world.set_light(id, Some(light));
    s
}

#[test]
fn gpu_mixed_an_unlit_hit_reads_its_unlit_colour() {
    let Some(mut r) = super::super::super::fixture::renderer() else {
        return;
    };
    let black = reading(&mut r, "an unlit black panel", &unlit([0.0; 3]));
    assert!(black.iter().all(|&v| v <= 4), "black, no sky: {black:?}");
    let [red, green, blue] = reading(&mut r, "an unlit red panel", &unlit([0.8, 0.1, 0.1]));
    assert!(
        red > 150 && green < 80 && blue < 80,
        "its own colour: {red} {green} {blue}"
    );
}
