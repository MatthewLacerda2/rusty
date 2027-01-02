//! A glowing patch on a wall over a floor. The two are flat, so the patch lights the floor,
//! the floor the wall and the wall the floor: a floor point takes odd bounces alone and a
//! wall point even ones, each a reach (1.5 × the radius) further along the corner.

use crate::postfx::effects::ssil;
use glam::Vec3;

use crate::test_gpu::ssil::{block, draw, eye, floor, on, pixel_at, renderer, view, H, W};
use rusty_components::Ssil;
use rusty_core::settings::quality::EffectQuality;
use rusty_scene::Scene;

/// Two hops from the patch.
const WALL: Vec3 = Vec3::new(-0.4, 0.6, -4.9);
/// Over one reach from it: three hops.
const FAR_FLOOR: Vec3 = Vec3::new(0.4, 0.0, -4.55);

fn corner(bounces: u32, intensity: f32) -> Scene {
    let mut scene = floor(Ssil {
        bounces,
        radius: 1.0,
        quality: EffectQuality::Custom,
        samples: 32,
        ..on(intensity)
    });
    scene.ambient_color = Vec3::ZERO;
    let wall = (Vec3::new(0.0, 1.5, -5.0), Vec3::new(8.0, 3.0, 0.2));
    block(&mut scene, "wall", wall, [0.9; 3]);
    let patch = (Vec3::new(-2.0, 0.5, -4.89), Vec3::new(1.0, 1.0, 0.02));
    block(&mut scene, "patch", patch, [0.0; 3]);
    scene.materials.get_mut("patch").unwrap().emissive = [8.0; 3];
    scene
}

/// The settled bounce about `p`: 3 × 3 pixels of the HDR result.
fn at(r: &mut crate::Renderer, scene: &Scene, p: Vec3) -> Vec3 {
    let mut v = view(r);
    for _ in 0..12 {
        draw(r, &mut v, scene, &eye(0.0));
    }
    let result = ssil::result_texels(&v.post_fx, &r.device, &r.queue);
    let (x, y) = pixel_at(p, 0.0);
    assert!(
        (1..W - 1).contains(&x) && (1..H - 1).contains(&y),
        "{p} is off screen"
    );
    let near = (y - 1..=y + 1).flat_map(|y| (x - 1..=x + 1).map(move |x| (y * W + x) as usize));
    near.map(|i| result[i]).sum::<Vec3>() / 9.0
}

#[test]
fn gpu_light_goes_one_surface_further_with_each_bounce() {
    let Some(mut r) = renderer() else { return };
    let mut lit = |bounces, p| at(&mut r, &corner(bounces, 1.0), p).x;
    let wall = [1, 2, 3].map(|n| lit(n, WALL));
    let far = [1, 2, 3, 5].map(|n| lit(n, FAR_FLOOR));
    eprintln!("[ssil] two hops at 1, 2, 3: {wall:?}; three hops at 1, 2, 3, 5: {far:?}");
    assert_eq!(wall[0], 0.0, "two hops, one bounce");
    assert!(wall[1] > 1e-3 && wall[2] > 1e-3, "two hops, two bounces");
    assert!(far[2] > 1e-4, "three hops, three bounces");
    // The blur carries a trace of the wall's two-hop light over the corner.
    assert!(
        far[0] == 0.0 && far[1] < far[2] * 0.1,
        "three hops, two bounces"
    );
    assert!(far[3] > far[2], "the fifth bounce adds its own");
}

#[test]
fn gpu_the_intensity_scales_every_bounce_once() {
    let Some(mut r) = renderer() else { return };
    let mut lit = |intensity, p| at(&mut r, &corner(3, intensity), p).x;
    for p in [WALL, FAR_FLOOR] {
        let (one, two) = (lit(1.0, p), lit(2.0, p));
        eprintln!("[ssil] at {p}: {one} at intensity 1, {two} at 2");
        // Rounding to f16 alone; measured on lavapipe.
        assert!(
            one > 0.0 && (two / one - 2.0).abs() < 0.02,
            "{two} vs {one}"
        );
    }
}

#[test]
fn gpu_a_surface_passes_on_its_diffuse_colour_and_a_metal_nothing() {
    let Some(mut r) = renderer() else { return };
    let mut wall = |colour, metallic| {
        let mut scene = corner(3, 1.0);
        let floor = scene.materials.get_mut("floor").unwrap();
        (floor.base_color, floor.metallic) = (colour, metallic);
        at(&mut r, &scene, WALL)
    };
    let (white, green) = (wall([0.9; 3], 0.0), wall([0.05, 0.9, 0.05], 0.0));
    let metal = wall([0.9; 3], 1.0);
    eprintln!("[ssil] the wall over a white floor {white}, a green one {green}, a metal {metal}");
    assert!(
        (white.x - white.y).abs() < white.y * 0.05,
        "white stays grey"
    );
    assert!(green.y > green.x * 4.0, "the green floor tints the wall");
    assert_eq!(metal, Vec3::ZERO, "a metal floor has no diffuse to pass on");
}
