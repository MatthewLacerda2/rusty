//! How fast, and how truly, a patch follows light that changes near it.

use super::light::LIT;
use super::*;

/// Of the floor's patches inside the box, what each holds, by its cell.
pub(super) fn held(
    r: &Renderer,
    view: &RenderView,
    (lo, hi): (Vec3, Vec3),
) -> Vec<([i32; 3], Vec3)> {
    let mut all = patches(r, view);
    all.retain(|p| p.faces(Vec3::Y) && p.at().cmpge(lo).all() && p.at().cmple(hi).all());
    let mut all: Vec<_> = all.iter().map(|p| (p.cell, p.irradiance())).collect();
    all.sort_unstable_by_key(|(cell, _)| *cell);
    all
}

/// How far each patch's light is off the same one's in `truth`, as a share of it (RMS).
fn apart(now: &[([i32; 3], Vec3)], truth: &[([i32; 3], Vec3)]) -> f32 {
    assert_eq!(now.len(), truth.len());
    let off = now
        .iter()
        .zip(truth)
        .map(|((_, a), (_, b))| a.x / b.x - 1.0);
    (off.map(|o| o * o).sum::<f32>() / now.len() as f32).sqrt()
}

/// Each patch's own error counts, not their mean's: neighbours that part are blotches.
#[test]
fn gpu_a_light_made_brighter_is_followed_to_what_every_patch_would_settle_on() {
    let Some(mut r) = renderer() else {
        return;
    };
    let (mut scene, sun) = walled();
    let mut view = ssil::view(&r);
    frames(&mut r, &mut view, &scene, &above(), 2 * SETTLED);
    scene.world.light_mut(sun).unwrap().intensity *= 4.0;
    frames(&mut r, &mut view, &scene, &above(), 30);
    let now = held(&r, &view, LIT);
    frames(&mut r, &mut view, &scene, &above(), 600);
    let truth = held(&r, &view, LIT);
    assert!(now.len() >= 8);
    let rms = apart(&now, &truth);
    eprintln!("[surface cache] brighter: {rms} off in 30 frames");
    assert!(rms < 0.12, "{rms}");
}

/// A panel few of a patch's rays land on: the settled light's noise is as large as its light.
#[test]
fn gpu_a_small_glow_put_out_is_gone_as_soon_as_a_large_one() {
    let Some(mut r) = renderer() else {
        return;
    };
    for side in [1.0, 0.5] {
        let mut scene = floor();
        scene.ambient_color = Vec3::ZERO;
        let panel = (Vec3::new(0.0, 1.5, -6.0), Vec3::new(side, side, 0.1));
        ssil::block(&mut scene, "panel", panel, [0.0; 3]);
        scene.materials.get_mut("panel").unwrap().emissive = [8.0; 3];
        let mut view = ssil::view(&r);
        frames(&mut r, &mut view, &scene, &above(), 4 * SETTLED);
        let near = (Vec3::new(-1.0, -0.1, -5.5), Vec3::new(1.0, 0.1, -3.5));
        let sum = |all: Vec<([i32; 3], Vec3)>| all.iter().map(|(_, l)| l.x).sum::<f32>();
        let before = sum(held(&r, &view, near));
        scene.materials.get_mut("panel").unwrap().emissive = [0.0; 3];
        let left = [30, 30].map(|n| {
            frames(&mut r, &mut view, &scene, &above(), n);
            sum(held(&r, &view, near)) / before
        });
        eprintln!("[surface cache] {side} m panel, {before}: left {left:?} at 30 and 60 frames");
        assert!(before > 0.05, "{before}");
        assert!(left[0] < 0.1 && left[1] < 0.04, "{side} m: {left:?}");
    }
}

/// Little of the floor's light is the panel's, so the rest is kept: no patch swings on few rays.
#[test]
fn gpu_a_small_glow_put_out_in_a_lit_place_leaves_the_rest_of_its_light_alone() {
    let Some(mut r) = renderer() else {
        return;
    };
    let mut scene = walled().0;
    let panel = (Vec3::new(0.0, 1.2, -4.0), Vec3::new(0.3, 0.3, 0.1));
    ssil::block(&mut scene, "panel", panel, [0.0; 3]);
    scene.materials.get_mut("panel").unwrap().emissive = [2.0, 0.0, 0.0];
    let mut view = ssil::view(&r);
    frames(&mut r, &mut view, &scene, &above(), 6 * SETTLED);
    let before = held(&r, &view, LIT);
    scene.materials.get_mut("panel").unwrap().emissive = [0.0; 3];
    let mut worst = 0.0f32;
    for _ in 0..16 {
        frames(&mut r, &mut view, &scene, &above(), 1);
        worst = apart(&held(&r, &view, LIT), &before).max(worst);
    }
    frames(&mut r, &mut view, &scene, &above(), 600);
    let own = apart(&held(&r, &view, LIT), &before);
    eprintln!("[surface cache] lit: the panel's own share {own}, moved {worst} in 16 frames");
    assert!(before.len() >= 8 && own > 0.01, "{own}");
    assert!(worst < 1.5 * own, "{worst} against {own}");
}

#[test]
fn gpu_a_ray_that_misses_during_a_sky_fade_reads_both_skies() {
    let Some(mut r) = renderer() else {
        return;
    };
    let sky = |name, rgb| rusty_test_support::panorama::fixture(name, rgb, rgb, 0);
    let mut scene = floor();
    scene.ambient.mode = rusty_scene::AmbientMode::Skybox;
    scene.skybox_path = sky("miss_red.png", [200, 20, 20]);
    scene.begin_sky_fade(&sky("miss_blue.png", [20, 20, 200]), 1.0);
    scene.sky_loaded(true);
    scene.tick_sky_fade(0.5);
    let mut view = ssil::view(&r);
    frames(&mut r, &mut view, &scene, &above(), SETTLED);
    let everywhere = (Vec3::splat(-100.0), Vec3::splat(100.0));
    let (got, n) = mean(&patches(&r, &view), everywhere);
    let want = scene.drawn_ambient().radiance().at(Vec3::Y);
    eprintln!("[surface cache] fading sky: {got} of {n}, the ambient {want}");
    assert!((got - want).abs().max_element() < 0.05 * want.x, "{got}");
    assert!((want.x - want.z).abs() < 0.01 && want.x > 3.0 * want.y);
}
