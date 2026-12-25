//! Objects that glow: small ones, found on purpose, and one too bright for the screen's targets.

use super::*;
use crate::postfx::effects::surface_cache::gpu::screen::crawl;
use rusty_components::RenderMode;

fn eye() -> Camera {
    Camera::new(Vec3::new(2.5, 1.5, 2.5), -135.0, -10.0)
}

/// A cube of one power, whatever its side.
fn glowing(side: f32) -> Scene {
    let mut scene = closed(0.0, Vec3::new(6.0, 3.0, 6.0), [0.5; 3]);
    let cube = (Vec3::new(0.5, 1.2, 0.0), Vec3::splat(side));
    ssil::block(&mut scene, "cube", cube, BLACK);
    scene.materials.get_mut("cube").unwrap().emissive = [4.0 / (side * side); 3];
    scene
}

/// The large one is past what a ray is aimed at: chance finds it.
#[test]
fn gpu_a_small_glow_holds_still_and_gives_what_a_large_one_of_its_power_does() {
    let Some(mut r) = renderer() else {
        return;
    };
    let small = glowing(0.15);
    let most = crawl(&mut r, &small, &eye());
    assert!(most <= 6, "{most} levels");
    let [small, large] = [small, glowing(1.2)].map(|scene| {
        let mut view = ssil::view(&r);
        frames(&mut r, &mut view, &scene, &eye(), 2 * SETTLED);
        everywhere(&r, &view)
    });
    eprintln!("[surface cache] a glow 0.15 m wide gives {small}, 1.2 m {large}");
    assert!((small / large - 1.0).abs() < 0.12, "{small} and {large}");
}

/// A light far past what the screen's half floats hold.
#[test]
fn gpu_a_glow_of_300000_leaves_no_infinity_or_nan_on_screen() {
    let Some(mut r) = renderer() else {
        return;
    };
    let mut scene = closed(0.0, Vec3::new(4.0, 3.0, 4.0), [0.5; 3]);
    let panel = (Vec3::new(-0.5, 1.5, -1.8), Vec3::splat(1.0));
    ssil::block(&mut scene, "panel", panel, BLACK);
    scene.materials.get_mut("panel").unwrap().emissive = [300_000.0; 3];
    let cam = Camera::new(Vec3::new(1.5, 1.5, 1.5), -135.0, -10.0);
    let mut view = ssil::view(&r);
    let mut most = 0.0f32;
    for _ in 0..4 {
        frames(&mut r, &mut view, &scene, &cam, 24);
        let light = corner::read(&r, &view);
        assert!(light.iter().all(|l| l.is_finite()), "not finite");
        most = light.iter().map(|l| l.max_element()).fold(most, f32::max);
    }
    eprintln!("[surface cache] a glow of 300000: at most {most} on screen");
    // Past 65504 some adapters write an infinity, lavapipe that number.
    assert!(most > 60_000.0 && most < 65_504.0, "{most}");
}

/// They take no ray from the bulb.
#[test]
fn gpu_a_bulb_among_clear_tubes_holds_still() {
    let Some(mut r) = renderer() else {
        return;
    };
    let mut scene = glowing(0.15);
    for i in 0..20 {
        let at = Vec3::new(0.3 * (i % 5) as f32 - 0.6, 1.8, 0.3 * (i / 5) as f32 - 0.5);
        let name = format!("tube {i}");
        ssil::block(&mut scene, &name, (at, Vec3::splat(0.15)), BLACK);
        let tube = scene.materials.get_mut(&name).unwrap();
        (tube.emissive, tube.render_mode) = ([4.0 / 0.0225; 3], RenderMode::Transparent);
    }
    let most = crawl(&mut r, &scene, &eye());
    assert!(most <= 6, "{most} levels");
}
