use glam::Vec3;

use super::fixture::{fade_from, fresh_frame, near, settle, Swap, DEEP};
use crate::motion::gpu_fixture::{eye, view, H, W};
use crate::test_gpu::headless_or_skip;
use rusty_components::{LodFadeMode, RenderMode, TaaReactive};

/// How far the middle's pixels stand from their mean on average, over the two levels' distance.
fn grain(px: &[u8]) -> f32 {
    let middle = (H / 2 - 6..H / 2 + 6).flat_map(|y| (W / 2 - 6..W / 2 + 6).map(move |x| (x, y)));
    let green: Vec<f32> = middle
        .map(|(x, y)| f32::from(px[((y * W + x) * 4 + 1) as usize]) / 255.0)
        .collect();
    let mean = green.iter().sum::<f32>() / green.len() as f32;
    green.iter().map(|g| (g - mean).abs()).sum::<f32>() / green.len() as f32
}

/// TAA moves the pattern and averages it, where a still one would leave each pixel one level.
fn assert_taa_blends_away(what: &str, mut swap: Swap) {
    let Some(mut r) = headless_or_skip(W, H) else {
        return;
    };
    let cam = swap.scene.world.ids_with_camera()[0];
    let mut settled = |on: bool, n: u32| {
        swap.scene.world.camera_mut(cam).unwrap().taa_active = on;
        let mut v = view(&r);
        grain(&settle(&mut r, &mut v, &swap.scene, &eye(0.0), n))
    };
    let still = settled(false, 1);
    let blended = [32, 33, 34].map(|n| settled(true, n));
    eprintln!("[lod fade] {what}, grain: {blended:?} with TAA, {still} without");
    assert!(still > 0.4, "{what}, control: {still}");
    // 0.03 to 0.04 on lavapipe.
    assert!(blended.iter().all(|&g| g < 0.08), "{what}: {blended:?}");
}

#[test]
fn gpu_taa_blends_the_pattern_away() {
    assert_taa_blends_away("opaque", Swap::new(0.5));
}

/// A whole translucent tells TAA to drop the history, which a fading one needs.
#[test]
fn gpu_taa_blends_a_translucents_pattern_away() {
    for reactive in [TaaReactive::Auto, TaaReactive::Full] {
        let mut swap = Swap::new(0.5).drawn_as(RenderMode::Transparent);
        for name in ["red", "green"] {
            let worn = swap.scene.materials.get_mut(name).unwrap();
            (worn.alpha, worn.reactive) = (0.9, reactive);
        }
        assert_taa_blends_away(&format!("{reactive:?}"), swap);
    }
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
    let seen = cube.faces[crate::ibl::faces::CubemapFace::NegZ as usize].iter();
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
