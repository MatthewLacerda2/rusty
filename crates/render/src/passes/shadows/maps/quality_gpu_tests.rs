use super::gpu_tests::{draw, set_casting, view, yard, NONE, RES};
use super::Casting;
use crate::Renderer;
use glam::Vec3;
use rusty_components::LightMode;
use rusty_core::settings::quality::LampAtlas;
use rusty_scene::Scene;

const BOTH: Casting = Casting {
    sun: true,
    lamps: true,
};

fn sides(r: &Renderer) -> [u32; 2] {
    let s = &r.shadow_renderer;
    [s.active_texture.width(), s.atlas.texture.width()]
}

fn lit_yard() -> (Scene, u32, u32) {
    let (mut scene, sun, lamp) = yard();
    scene.world.light_mut(sun).unwrap().mode = LightMode::Realtime;
    set_casting(&mut scene, lamp, true);
    (scene, sun, lamp)
}

#[test]
fn gpu_a_new_size_is_drawn_the_frame_it_is_set_and_the_other_maps_stay() {
    let Some((mut r, pair)) = crate::test_gpu::headless_pair_or_skip(RES, RES) else {
        return;
    };
    let (scene, ..) = lit_yard();
    let mut kept = view(&r);
    draw(&mut r, &mut kept, &scene);
    assert_eq!(sides(&r), [1024, 2048]);
    let maps = r.shadow_renderer.views();
    draw(&mut r, &mut kept, &scene);
    assert!(
        maps == r.shadow_renderer.views(),
        "kept while no size moves"
    );

    r.quality.shadows.sun_resolution = 512;
    let coarse_sun = draw(&mut r, &mut kept, &scene);
    assert_eq!(sides(&r), [512, 2048]);
    assert!(r.shadow_renderer.views()[1] == maps[1], "the atlas stays");
    r.quality.shadows.sun_resolution = 1024;
    r.quality.shadows.lamp_atlas_resolution = LampAtlas::Side(512);
    let small_atlas = draw(&mut r, &mut kept, &scene);
    assert_eq!(sides(&r), [1024, 512]);
    assert_eq!(r.frame_counters.shadow_atlas_rebaked, 6, "every tile anew");

    // A renderer that never held another size draws the same.
    let mut fresh = pair.renderer(RES, RES);
    fresh.quality.shadows.lamp_atlas_resolution = LampAtlas::Side(512);
    let mut view = view(&fresh);
    assert!(draw(&mut fresh, &mut view, &scene) == small_atlas);
    fresh.quality.shadows.lamp_atlas_resolution = LampAtlas::Side(2048);
    fresh.quality.shadows.sun_resolution = 512;
    assert!(draw(&mut fresh, &mut view, &scene) == coarse_sun);
}

#[test]
fn gpu_shadows_off_draws_none_and_holds_no_map_until_they_are_back() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let (scene, ..) = lit_yard();
    let mut view = view(&r);
    let on = draw(&mut r, &mut view, &scene);
    r.quality.shadows.active = false;
    let off = draw(&mut r, &mut view, &scene);
    assert_eq!(r.shadow_renderer.made(), NONE);
    assert_eq!(r.frame_counters.shadow_draws, 0);
    let darker = on.iter().zip(&off).filter(|(a, b)| a < b).count();
    assert!(darker > 100, "the shadows went: {darker}");
    r.warm_shadow_maps(BOTH);
    assert_eq!(r.shadow_renderer.made(), NONE, "a load makes none either");
    r.quality.shadows.active = true;
    assert!(draw(&mut r, &mut view, &scene) == on);
    assert_eq!(r.shadow_renderer.made(), BOTH);
}

#[test]
fn gpu_a_lamp_past_the_distance_lights_unshadowed_and_the_sun_keeps_its_shadow() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let (mut scene, sun, lamp) = lit_yard();
    let mut view = view(&r);
    let near = draw(&mut r, &mut view, &scene);
    // The camera is 4.95 m from the lamp.
    r.quality.shadows.lamp_distance = 4.9;
    let far = draw(&mut r, &mut view, &scene);
    let c = r.frame_counters;
    assert_eq!((c.shadow_atlas_tiles, c.shadow_lights_dropped), (0, 0));
    assert!(near != far && r.shadow_renderer.cascades.len() == 4);
    set_casting(&mut scene, lamp, false);
    assert!(far == draw(&mut r, &mut view, &scene), "as if it cast none");

    // Inside the distance's last tenth the shadow is part gone.
    scene.world.light_mut(sun).unwrap().mode = LightMode::Baked;
    let sum = |image: Vec<u8>| image.iter().map(|&c| u64::from(c)).sum::<u64>();
    let open = sum(draw(&mut r, &mut view, &scene));
    set_casting(&mut scene, lamp, true);
    let mut at = |distance| {
        r.quality.shadows.lamp_distance = distance;
        sum(draw(&mut r, &mut view, &scene))
    };
    let (whole, part) = (at(60.0), at(5.2));
    assert!(whole < part && part < open, "{whole} {part} {open}");
    r.quality.shadows.lamp_distance = 60.0;
    scene.world.light_mut(lamp).unwrap().shadow_fade_distance = 4.9;
    assert_eq!(sum(draw(&mut r, &mut view, &scene)), open, "its own wins");
}

#[test]
fn gpu_a_bakes_capture_reads_no_preset() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let (mut scene, sun, lamp) = lit_yard();
    // A bake draws no `Realtime` light.
    for id in [sun, lamp] {
        scene.world.light_mut(id).unwrap().mode = LightMode::Mixed;
    }
    for id in scene.world.ids_with_mesh() {
        scene.world.set_static(id, true);
    }
    let capture = |r: &mut Renderer| {
        let taken = r.capture_static_cubemap(&scene, Vec3::new(0.0, 5.0, 5.0), 16);
        taken.faces
    };
    let medium = capture(&mut r);
    let shadows = &mut r.quality.shadows;
    shadows.sun_resolution = 256;
    shadows.lamp_atlas_resolution = LampAtlas::Side(512);
    (shadows.sun_distance_scale, shadows.lamp_distance) = (0.125, 1.0);
    assert!(capture(&mut r) == medium);
    r.quality.shadows.active = false;
    assert!(capture(&mut r) == medium);
}
