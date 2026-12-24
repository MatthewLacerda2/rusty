use super::super::gpu_fixture::{centre, near, shot, RES};
use super::fixture::{empty, layers, read, slab, with_prepass};
use crate::{readback, RenderView, OFFSCREEN_FORMAT};
use glam::Vec3;
use rusty_components::particle::{Particle, ParticleEmitterComponent};
use rusty_scene::Camera;

fn renderer() -> Option<crate::Renderer> {
    crate::test_gpu::headless_or_skip(RES, RES)
}

#[test]
fn gpu_a_particle_adds_a_layer_over_the_wall() {
    let Some(mut r) = renderer() else { return };
    let (mut scene, cam) = empty();
    slab(&mut scene, "Wall", -3.0, None);
    let id = scene.add_entity("Sparks".into());
    let mut emitter = ParticleEmitterComponent::default();
    let at = Vec3::new(0.0, 0.0, -2.0);
    emitter.runtime.particles = vec![Particle::at(at, 2.0, [1.0; 4], 99.0)];
    scene.world.set_particles(id, Some(emitter));
    near(read(&mut r, &mut scene, cam), layers(2), "wall and sprite");
}

#[test]
fn gpu_shaded_is_unchanged_after_the_mode() {
    let Some(mut r) = renderer() else { return };
    let (mut scene, cam) = empty();
    slab(&mut scene, "Wall", -3.0, None);
    let shaded = shot(&mut r, &mut scene, Some(cam), "Shaded");
    assert_ne!(read(&mut r, &mut scene, cam), shaded, "the mode shows");
    assert_eq!(shot(&mut r, &mut scene, Some(cam), "Shaded"), shaded);
}

#[test]
fn gpu_the_free_cameras_mode_stays_off_the_entitys_view() {
    let Some(mut r) = renderer() else { return };
    let (mut scene, cam) = empty();
    slab(&mut scene, "Wall", -3.0, None);
    let shaded = centre(&mut r, &scene);
    assert_eq!(shot(&mut r, &mut scene, None, "Overdraw"), shaded);
    near(read(&mut r, &mut scene, cam), layers(1), "the entity's");
}

#[test]
fn gpu_the_count_follows_a_resize() {
    let Some(mut r) = renderer() else { return };
    let (mut scene, cam) = empty();
    slab(&mut scene, "Wall", -3.0, None);
    slab(&mut scene, "Near", -2.0, Some(super::fixture::glass()));
    shot(&mut r, &mut scene, Some(cam), "Overdraw");
    let mut view = RenderView::offscreen(&r.device, OFFSCREEN_FORMAT, RES, RES);
    for size in [RES, RES * 2, RES / 2] {
        view.resize(&r.device, size, size);
        let out = view.color_target_view().unwrap();
        let eye = Camera::new(Vec3::ZERO, -90.0, 0.0);
        r.render(&mut view, &scene, &eye, &out, false);
        let target = view.color_target().unwrap();
        let px = readback::read_texture_rgba8(&r.device, &r.queue, target, size, size);
        let i = ((size / 2 * size + size / 2) * 4) as usize;
        near([px[i], px[i + 1], px[i + 2]], layers(2), &format!("{size}"));
    }
}

/// Rows of overlapping boxes before the eye, on a ground just below it.
#[test]
fn gpu_grass_counts_each_layer_without_a_prepass_and_one_after_it() {
    let Some(mut r) = renderer() else { return };
    let (mut scene, cam) = empty();
    let ground = slab(&mut scene, "Ground", -6.0, None);
    let mut at = scene.world.transform_mut(ground).unwrap();
    (at.position.y, at.scale) = (-0.5, Vec3::new(4.0, 0.1, 8.0));
    drop(at);
    let grass = rusty_components::GrassRendererComponent {
        mesh: Some("Box".into()),
        density: 20.0,
        ..Default::default()
    };
    scene.world.set_grass_renderer(ground, Some(grass));
    r.depth_priming = false;
    let drawn = read(&mut r, &mut scene, cam);
    assert!(drawn != [0; 3] && drawn != layers(1), "several: {drawn:?}");
    with_prepass(&mut scene, cam);
    r.depth_priming = true;
    near(read(&mut r, &mut scene, cam), layers(1), "the nearest");
    assert_eq!(r.frame_counters.primed_passes, 1, "the forward pass primed");
}

/// One box standing on a ramp that faces the eye.
#[test]
fn gpu_the_ground_under_a_clump_is_not_shaded() {
    let Some(mut r) = renderer() else { return };
    r.depth_priming = false;
    let (mut scene, cam) = empty();
    let ground = slab(&mut scene, "Ground", -6.0, None);
    let mut at = scene.world.transform_mut(ground).unwrap();
    at.rotation = glam::Quat::from_rotation_x(0.7);
    at.scale = Vec3::new(1.5, 0.05, 1.5);
    drop(at);
    near(read(&mut r, &mut scene, cam), layers(1), "the ramp");
    let alone = (0..64).find(|&seed| {
        let grass = rusty_components::GrassRendererComponent {
            mesh: Some("Box".into()),
            density: 0.4,
            size: 3.0,
            size_variation: 0.0,
            seed,
            ..Default::default()
        };
        scene.world.set_grass_renderer(ground, Some(grass));
        read(&mut r, &mut scene, cam);
        r.frame_counters.grass_clumps == 1
    });
    assert!(alone.is_some(), "a seed that grows one");
    near(read(&mut r, &mut scene, cam), layers(1), "the box alone");
}

/// The wall is the ground's own mesh and material.
#[test]
fn gpu_grass_behind_a_wall_like_its_ground_is_not_shaded() {
    let Some(mut r) = renderer() else { return };
    r.depth_priming = false;
    for fixed in [false, true] {
        let (mut scene, cam) = empty();
        let ground = slab(&mut scene, "Ground", -6.0, None);
        let grass = rusty_components::GrassRendererComponent {
            mesh: Some("Box".into()),
            density: 20.0,
            max_slope: 90.0,
            ..Default::default()
        };
        let mut at = scene.world.transform_mut(ground).unwrap();
        at.rotation = glam::Quat::from_rotation_x(0.7);
        drop(at);
        scene.world.set_grass_renderer(ground, Some(grass));
        let bare = read(&mut r, &mut scene, cam);
        assert!(r.frame_counters.grass_clumps > 0, "grass in view");
        assert_ne!(bare, [0; 3], "and something at the centre");
        let wall = slab(&mut scene, "Wall", -2.0, None);
        for id in [ground, wall] {
            scene.world.set_static(id, fixed);
        }
        near(read(&mut r, &mut scene, cam), layers(1), "the wall alone");
    }
}
