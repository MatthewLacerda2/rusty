use super::floor_gpu_tests::{scene, GUN};
use super::gpu_tests::{offscreen, shot, H, W};
use super::MIN_INSTANCES;
use crate::Renderer;
use glam::Vec3;
use rusty_core::settings::quality::GpuOcclusionCulling::{self, Auto, Off, On};
use rusty_scene::{Camera, Scene};

const NONE: (bool, bool) = (false, false);
const GUNS: u32 = 3;

fn renderer(preset: GpuOcclusionCulling) -> Option<Renderer> {
    let mut r = crate::test_gpu::headless_or_skip(W, H)?;
    r.quality.gpu_occlusion_culling = preset;
    Some(r)
}

fn primed(r: &mut Renderer, scene: &Scene) -> u32 {
    let mut view = offscreen(r);
    let eye = Camera::new(Vec3::ZERO, -90.0, 0.0);
    shot(r, &mut view, scene, &eye).1.primed_passes
}

/// Metal never primes (`priming::recommended`).
fn passes(r: &Renderer, n: u32) -> u32 {
    n * u32::from(r.priming_recommended)
}

#[test]
fn gpu_a_camera_under_the_floor_primes_whatever_the_preset() {
    // The base camera draws 40: only its cull primes it, and `Auto` leaves it off.
    for (preset, base) in [(Off, 0), (Auto, 0), (On, 1)] {
        let Some(mut r) = renderer(preset) else {
            return;
        };
        let (mut scene, gun, parked) = scene(NONE);
        let want = passes(&r, base + 1);
        assert_eq!(primed(&mut r, &scene), want, "{preset:?}");
        scene.world.camera_mut(gun).unwrap().use_occlusion_culling = false;
        assert_eq!(primed(&mut r, &scene), want, "{preset:?}, its flag off");
        scene.world.camera_mut(gun).unwrap().use_occlusion_culling = true;
        let (last, more) = parked[..(MIN_INSTANCES - GUNS) as usize]
            .split_last()
            .unwrap();
        for &id in more {
            scene.world.set_layer(id, GUN);
        }
        assert_eq!(primed(&mut r, &scene), want, "{preset:?}: one under");
        scene.world.set_layer(*last, GUN);
        let at_floor = passes(&r, 2 * base);
        assert_eq!(primed(&mut r, &scene), at_floor, "{preset:?}: at the floor");
    }
}

#[test]
fn gpu_a_camera_with_nothing_for_a_prepass_records_none() {
    let Some(mut r) = renderer(Off) else {
        return;
    };
    let (mut scene, ..) = scene(NONE);
    let guns: Vec<_> = (scene.world.ids_with_mesh_where(|_| true).into_iter())
        .filter(|&id| scene.world.layer(id) == GUN)
        .collect();
    assert_eq!(guns.len() as u32, GUNS);
    for &id in &guns {
        // A light's own mesh is unlit, and in no prepass.
        let lamp = rusty_scene::create::default_light();
        scene.world.set_light(id, Some(lamp));
    }
    assert_eq!(primed(&mut r, &scene), 0, "only unlit meshes");
    for &id in &guns {
        scene.world.set_active(id, false);
    }
    assert_eq!(primed(&mut r, &scene), 0, "nothing at all");
}

#[test]
fn gpu_a_capture_of_the_static_objects_never_primes() {
    let Some(mut r) = renderer(Off) else {
        return;
    };
    let (mut scene, ..) = scene(NONE);
    for id in scene.world.ids_with_mesh_where(|_| true) {
        scene.world.set_static(id, true);
    }
    let want = passes(&r, 1);
    assert_eq!(primed(&mut r, &scene), want, "control");
    r.capture.static_only = true;
    assert_eq!(primed(&mut r, &scene), 0);
}
