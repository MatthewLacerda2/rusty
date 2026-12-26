use glam::{Vec2, Vec3};

use super::*;
use crate::{readback, RenderView, Renderer, OFFSCREEN_FORMAT};
use rusty_components::particle::{Particle, ParticleLights};
use rusty_components::ParticleEmitterComponent;
use rusty_scene::create::{create_entity, Primitive};
use rusty_scene::Camera;

const W: u32 = 128;
const H: u32 = 96;

fn camera() -> Camera {
    Camera::new(Vec3::new(0.0, 12.0, 0.0), -90.0, -89.0)
}

/// A dark floor under one green particle at `at`.
fn scene(at: Vec3, enabled: bool) -> Scene {
    let mut scene = Scene::new();
    scene.skybox_path = String::new();
    scene.ambient_intensity = 0.0;
    let floor = create_entity(&mut scene, "Floor", Some(Primitive::Plane));
    scene.world.transform_mut(floor).unwrap().scale = Vec3::new(30.0, 1.0, 30.0);
    let id = scene.add_entity("Glow".to_string());
    let mut emitter = ParticleEmitterComponent {
        lights: ParticleLights {
            enabled,
            intensity: 8.0,
            range: 100.0,
            ..Default::default()
        },
        ..Default::default()
    };
    // Small enough that the sprite itself covers none of the pixels read.
    let mut particle = Particle::at(at, 0.03, [0.0, 1.0, 0.0, 1.0], 99.0);
    particle.light = true;
    emitter.runtime.particles = vec![particle];
    scene.world.set_particles(id, Some(emitter));
    scene
}

/// The floor's colour a little way from under `x`.
fn floor_at(renderer: &mut Renderer, scene: &Scene, x: f32) -> [u8; 3] {
    let mut view = RenderView::offscreen(&renderer.device, OFFSCREEN_FORMAT, W, H);
    let out = view.color_target_view().unwrap();
    renderer.render(&mut view, scene, &camera(), &out, false);
    let texture = view.color_target().unwrap();
    let px = readback::read_texture_rgba8(&renderer.device, &renderer.queue, texture, W, H);
    let size = Vec2::new(W as f32, H as f32);
    let at = camera().world_to_screen(Vec3::new(x + 0.5, 0.0, 0.0), size);
    let (x, y) = (at.position.x as u32, H - 1 - at.position.y as u32);
    let i = ((y * W + x) * 4) as usize;
    [px[i], px[i + 1], px[i + 2]]
}

#[test]
fn gpu_a_particle_lights_the_floor_in_its_colour_and_the_light_goes_with_it() {
    let Some(mut renderer) = crate::test_gpu::headless_or_skip(W, H) else {
        return;
    };
    let (left, right) = (Vec3::new(-3.0, 0.5, 0.0), Vec3::new(3.0, 0.5, 0.0));
    let [r, g, b] = floor_at(&mut renderer, &scene(left, true), left.x);
    let [_, dark, _] = floor_at(&mut renderer, &scene(left, false), left.x);
    assert!(g > dark.saturating_add(40), "lit: {g} against {dark}");
    assert!(
        g > r.saturating_add(40) && g > b.saturating_add(40),
        "{r} {g} {b}"
    );

    let moved = scene(right, true);
    let [_, there, _] = floor_at(&mut renderer, &moved, right.x);
    let [_, left_behind, _] = floor_at(&mut renderer, &moved, left.x);
    assert!(there > dark.saturating_add(40), "it came along: {there}");
    assert!(
        left_behind < dark.saturating_add(10),
        "and left: {left_behind}"
    );
}

#[test]
fn gpu_a_lit_particle_is_lit_by_its_own_emitters_light() {
    let Some(mut renderer) = crate::test_gpu::headless_or_skip(W, H) else {
        return;
    };
    let mut puff_under = |enabled| {
        let mut scene = scene(Vec3::new(1.5, 0.5, 0.0), enabled);
        let id = scene.find_entity_by_name("Glow").expect("the emitter");
        {
            let mut emitter = scene.world.particles_mut(id).expect("its component");
            emitter.render.lit = true;
            let puff = Particle::at(Vec3::new(0.0, 1.0, 0.0), 2.0, [1.0; 4], 99.0);
            emitter.runtime.particles.push(puff);
        }
        // Read through the puff's middle, half a metre from the floor point under it.
        floor_at(&mut renderer, &scene, -0.5)
    };
    let ([_, lit, _], [_, dark, _]) = (puff_under(true), puff_under(false));
    assert!(lit > dark.saturating_add(20), "lit: {lit} against {dark}");
}

#[test]
fn a_bakes_capture_gathers_no_particle_light() {
    let scene = scene(Vec3::ZERO, true);
    assert_eq!(particle_lights(&scene, false).len(), 1);
    assert!(particle_lights(&scene, true).is_empty());
}

#[test]
fn gpu_the_shadow_atlas_and_the_surface_cache_are_staged_no_particle_light() {
    let Some(mut renderer) = crate::test_gpu::headless_or_skip(W, H) else {
        return;
    };
    floor_at(&mut renderer, &scene(Vec3::ZERO, true), 0.0);
    assert_eq!(renderer.frame_counters.lights_visible, 1);
    assert!(renderer.clusters.staged().is_empty());
}
