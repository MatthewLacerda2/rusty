//! The density rides in the retained record only while a camera draws `LightmapDensity`.

use glam::Vec3;

use super::fixture::{frame, held, yard, RES};
use rusty_scene::view_mode::ViewMode;
use rusty_scene::Scene;

const MODE: &str = "LightmapDensity";

/// The edge packed in `Prop_0`'s retained record (a box, made static).
fn edge(r: &crate::Renderer, scene: &Scene) -> u32 {
    let id = scene.find_entity_by_name("Prop_0").unwrap();
    let all = held(r, scene);
    let (_, _, object, _) = all.iter().find(|h| h.0 == id).expect("held");
    object.in_bake >> 16
}

fn set_mode(scene: &mut Scene, mode: &str) {
    let mode = ViewMode::parse(mode).unwrap();
    scene.cameras.view_modes.set(None, mode);
}

fn static_yard() -> Scene {
    let mut scene = yard(3);
    let id = scene.find_entity_by_name("Prop_0").unwrap();
    scene.world.set_static(id, true);
    scene
}

#[test]
fn gpu_entering_the_mode_packs_the_edge_leaving_packs_none_and_an_edit_repacks() {
    let Some((mut r, _)) = crate::test_gpu::headless_pair_or_skip(RES, RES) else {
        return;
    };
    let mut scene = static_yard();
    frame(&mut r, &scene);
    assert_eq!(edge(&r, &scene), 0, "Shaded sizes none");
    set_mode(&mut scene, MODE);
    frame(&mut r, &scene);
    let entered = edge(&r, &scene);
    assert!(entered > 0, "entering packs the edge");
    scene.lighting_settings.lightmaps.texels_per_unit = 16.0;
    frame(&mut r, &scene);
    assert!(edge(&r, &scene) > entered, "an edit in the mode repacks");
    set_mode(&mut scene, "Shaded");
    frame(&mut r, &scene);
    assert_eq!(edge(&r, &scene), 0, "leaving packs 0");
}

#[test]
fn gpu_in_shaded_a_load_a_move_and_an_edit_leave_the_edge_zero() {
    let Some((mut r, _)) = crate::test_gpu::headless_pair_or_skip(RES, RES) else {
        return;
    };
    let mut scene = static_yard();
    frame(&mut r, &scene);
    assert_eq!(edge(&r, &scene), 0, "a load");
    let id = scene.find_entity_by_name("Prop_0").unwrap();
    scene.world.transform_mut(id).unwrap().position += Vec3::X;
    frame(&mut r, &scene);
    assert_eq!(edge(&r, &scene), 0, "a move");
    scene.lighting_settings.lightmaps.texels_per_unit = 16.0;
    frame(&mut r, &scene);
    assert_eq!(edge(&r, &scene), 0, "an edit to texelsPerUnit");
}
