use glam::Vec3;

use super::{pole, set_strength, sunlit, Sway, FURTHEST};
use crate::gpu::pipelines::surface::cut_depth_tests::{frame, RES};
use rusty_scene::create::{create_entity, Primitive};
use rusty_scene::{Camera, Scene};

fn over_a_floor(shader: Option<&str>, strength: f32) -> Scene {
    let mut scene = sunlit(FURTHEST);
    create_entity(&mut scene, "Floor", Some(Primitive::Plane));
    pole(&mut scene, Vec3::ZERO, shader);
    if shader.is_some() {
        set_strength(&mut scene, strength);
    }
    scene
}

#[test]
fn gpu_a_plant_of_strength_0_draws_as_with_no_block() {
    let sway = Sway::bake("still");
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let cam = Camera::new(Vec3::new(1.0, 3.0, 8.0), -95.0, -10.0);
    let plain = frame(&mut r, &over_a_floor(None, 0.0), &cam);
    let still = frame(&mut r, &over_a_floor(Some(&sway.0), 0.0), &cam);
    let leaning = frame(&mut r, &over_a_floor(Some(&sway.0), 0.25), &cam);
    let apart = |a: &[u8]| a.iter().zip(&plain).filter(|(x, y)| x != y).count();
    assert_eq!(apart(&still), 0, "of {} bytes", plain.len());
    assert!(apart(&leaning) > 500, "control: it leans");
}

/// The mean x, in metres, of the shadowed floor in a band the top's shadow falls on, seen from
/// straight above it with the pole out of the frame.
fn shadow_x(r: &mut crate::Renderer, scene: &Scene, far: f32) -> f32 {
    const UP: f32 = 2.0;
    let cam = Camera::new(Vec3::new(0.0, UP, far), -90.0, -89.9);
    let px = frame(r, scene, &cam);
    let row = &px[(RES * RES / 2 * 4) as usize..][..(RES * 4) as usize];
    let luma: Vec<f32> = row.chunks(4).map(|p| f32::from(p[1])).collect();
    let (lit, dark) = luma
        .iter()
        .fold((0.0f32, 255.0f32), |(a, b), &l| (a.max(l), b.min(l)));
    assert!(lit > dark + 20.0, "no shadow in the band: {luma:?}");
    let shaded = luma.iter().enumerate();
    let shaded = shaded.filter(|(_, &l)| l < (lit + dark) / 2.0);
    let (sum, n) = shaded.fold((0.0, 0.0), |(s, n), (x, _)| (s + x as f32 + 0.5, n + 1.0));
    let half = UP / cam.build_view_projection(1.0).x_axis.x.abs();
    (sum / n / RES as f32 * 2.0 - 1.0) * half
}

#[test]
fn gpu_a_static_plants_shadow_moves_with_it() {
    let sway = Sway::bake("shadow");
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let mut scene = over_a_floor(Some(&sway.0), 0.25);
    let pole = scene.world.ids_with_mesh().into_iter().max().unwrap();
    scene.world.set_static(pole, true);
    // The sun stands 1 rad over the horizon: 3 m up the pole shades the floor 3 / tan(1) behind it.
    let far = -3.0 / 1.0f32.tan();
    let height = 3.0;
    let leaning = shadow_x(&mut r, &scene, far);
    scene.shader_time = 0.0;
    let upright = shadow_x(&mut r, &scene, far);
    let expected = super::leant(0.25, height).x;
    eprintln!("[sway] shadow at {upright} m upright, {leaning} m leaning, expected {expected}");
    assert!(upright.abs() < 0.1, "{upright}");
    assert!((leaning - expected).abs() < 0.15, "{leaning}");
}
