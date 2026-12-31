//! What a load, Play and Stop, the preset and shadows off do to the size the atlas grew to.

use super::gpu_tests::{on_card, room, side_by_side, ROOMY};
use crate::passes::shadows::atlas::AtlasSize;
use crate::passes::shadows::maps::gpu_tests::{draw, view, RES};
use rusty_core::settings::quality::LampAtlas;

#[test]
fn gpu_another_scene_is_fitted_at_once_and_play_and_stop_change_nothing() {
    let Some((mut r, mut view)) = on_card(ROOMY) else {
        return;
    };
    let (mut large, small) = (room(4), room(1));
    draw(&mut r, &mut view, &large);
    assert_eq!(side_by_side(&r), [4096, 2048]);
    let maps = r.shadow_renderer.views();
    for playing in [true, false] {
        large.set_playing(playing);
        draw(&mut r, &mut view, &large);
        assert!(r.shadow_renderer.views() == maps, "playing: {playing}");
    }
    draw(&mut r, &mut view, &small);
    assert_eq!(side_by_side(&r), [2048, 1024], "a load waits for nothing");
    let dark = room(0);
    draw(&mut r, &mut view, &dark);
    assert!(!r.shadow_renderer.made().lamps);
}

#[test]
fn gpu_the_preset_and_shadows_off_let_go_of_the_size_it_grew_to() {
    let Some((mut r, mut view)) = on_card(ROOMY) else {
        return;
    };
    let mut scene = room(4);
    let auto = draw(&mut r, &mut view, &scene);
    r.quality.shadows.lamp_atlas_resolution = LampAtlas::Side(512);
    draw(&mut r, &mut view, &scene);
    assert_eq!(side_by_side(&r), [512, 512], "a number is taken at once");
    r.quality.shadows.lamp_atlas_resolution = LampAtlas::Auto;
    assert!(
        draw(&mut r, &mut view, &scene) == auto,
        "and so is \"auto\""
    );
    r.quality.shadows.active = false;
    draw(&mut r, &mut view, &scene);
    assert_eq!(side_by_side(&r), [1, 1]);
    r.quality.shadows.active = true;
    assert!(draw(&mut r, &mut view, &scene) == auto);
    assert_eq!(side_by_side(&r), [4096, 2048]);

    r.quality.shadows.active = false;
    let lamps = scene.world.ids_with_light();
    for &id in &lamps[1..] {
        scene.world.set_active(id, false);
    }
    draw(&mut r, &mut view, &scene);
    r.quality.shadows.active = true;
    draw(&mut r, &mut view, &scene);
    assert_eq!(side_by_side(&r), [2048, 1024], "what is wanted now");
}

#[test]
fn gpu_a_headless_renderer_is_as_on_a_card_that_cannot_say_until_asked() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    r.pretend_card(ROOMY);
    let (scene, mut view) = (room(4), view(&r));
    draw(&mut r, &mut view, &scene);
    assert_eq!(r.shadow_renderer.atlas.size(), AtlasSize::UNSAID);
    r.fit_memory(true);
    r.pretend_card(|_| None);
    draw(&mut r, &mut view, &scene);
    assert_eq!(r.shadow_renderer.atlas.size(), AtlasSize::UNSAID);
}

#[test]
fn gpu_two_squares_side_by_side_draw_what_a_square_does() {
    let Some((mut r, mut view)) = on_card(ROOMY) else {
        return;
    };
    let scene = room(1);
    let wide = draw(&mut r, &mut view, &scene);
    assert_eq!(side_by_side(&r), [2048, 1024]);
    r.quality.shadows.lamp_atlas_resolution = LampAtlas::Side(2048);
    let square = draw(&mut r, &mut view, &scene);
    assert_eq!(side_by_side(&r), [2048, 2048]);
    assert!(wide == square);
}
