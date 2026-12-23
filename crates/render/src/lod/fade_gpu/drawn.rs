use glam::Vec3;

use super::fixture::{fade_from, fresh_frame, near, settle, Swap, DEEP};
use crate::motion::gpu_fixture::{eye, view, H, W};
use crate::test_gpu::headless_or_skip;
use rusty_components::LodFadeMode;
use rusty_scene::Scene;

/// TAA moves the pattern and averages it: a pixel settles between the two levels, where a still
/// pattern would leave it one of them.
#[test]
fn gpu_taa_blends_the_pattern_away() {
    let Some(mut r) = headless_or_skip(W, H) else {
        return;
    };
    let mut swap = Swap::new(0.5);
    let cam = swap.scene.world.ids_with_camera()[0];
    let taa = |scene: &mut Scene, on| scene.world.camera_mut(cam).unwrap().taa_active = on;
    let mut mixed = |on: bool| {
        taa(&mut swap.scene, on);
        let mut v = view(&r);
        let px = settle(&mut r, &mut v, &swap.scene, &eye(0.0), 32);
        let middle =
            (H / 2 - 6..H / 2 + 6).flat_map(|y| (W / 2 - 6..W / 2 + 6).map(move |x| (x, y)));
        let both = middle.filter(|&(x, y)| {
            let p = &px[((y * W + x) * 4) as usize..][..2];
            p[0] > 60 && p[1] > 60
        });
        both.count() as f32 / 144.0
    };
    let (blended, dithered) = (mixed(true), mixed(false));
    eprintln!("[lod fade] mixed pixels: {blended} with TAA, {dithered} without");
    assert_eq!(dithered, 0.0, "control: without it each pixel is one level");
    assert!(blended > 0.95, "{blended} of the middle blends");
}

#[test]
fn gpu_a_capture_shows_one_level() {
    let Some(mut r) = headless_or_skip(W, H) else {
        return;
    };
    let swap = Swap::new(0.5).statics();
    // A face sees 90°, so the band is set for it.
    let mut scene = swap.scene;
    fade_from(&mut scene, swap.group, (DEEP, 90.0), 0.5);
    let cube = r.capture_static_cubemap(&scene, Vec3::ZERO, 32);
    let seen = cube.faces[crate::CubemapFace::NegZ as usize].iter();
    let (mut red, mut green) = (0, 0);
    for texel in seen {
        red += u32::from(texel.x > 0.5);
        green += u32::from(texel.y > 0.5);
    }
    assert!(red > 50 && green == 0, "{red} red texels, {green} green");
}

#[test]
fn gpu_outside_the_band_one_level_is_drawn_as_with_fading_off() {
    let Some(mut r) = headless_or_skip(W, H) else {
        return;
    };
    let mut drawn = |swap: Swap| {
        let px = fresh_frame(&mut r, &swap.scene, &eye(0.0));
        let c = r.frame_counters;
        (
            px,
            [
                u64::from(c.draw_calls),
                c.triangles,
                c.visible_entities.into(),
            ],
        )
    };
    // Twice the band's width above where it starts.
    let off = drawn(Swap::new(2.0).mode(LodFadeMode::None));
    assert!(drawn(Swap::new(2.0)) == off, "one level, at the same cost");
    let inside = drawn(Swap::new(0.5));
    assert_eq!(inside.1[2], off.1[2] + 1, "control: inside it both draw");
    let off_inside = drawn(Swap::new(0.5).mode(LodFadeMode::None));
    assert!(off_inside == off, "off, the band is nothing");
}

#[test]
fn gpu_a_level_past_the_last_fades_to_nothing() {
    let Some(mut r) = headless_or_skip(W, H) else {
        return;
    };
    let mut swap = Swap::new(0.5);
    let whole = swap.alone(&mut r, 0);
    let mut lod = swap.scene.world.lod_group_mut(swap.group).unwrap();
    lod.levels[1].renderers.clear();
    drop(lod);
    swap.scene.world.set_active(swap.levels[1], false);
    let faded = fresh_frame(&mut r, &swap.scene, &eye(0.0));
    let lit = |px: &[u8]| px.chunks(4).filter(|p| p[0] > 100).count() as f32;
    assert!(lit(&whole) > 500.0, "control: the sphere shows");
    let left = lit(&faded) / lit(&whole);
    assert!(near(left, 0.5), "{left} of it is left");
}
