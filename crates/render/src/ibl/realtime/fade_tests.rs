//! The fade from the shown cube to a finished one, on the game's UI clock.

use glam::Vec3;

use super::mode_tests::{frame, realtime};
use super::room_tests::RES;
use crate::{readback, RenderView, Renderer, OFFSCREEN_FORMAT};
use rusty_components::{MaterialAsset, MaterialComponent};
use rusty_scene::{Camera, MeshComponent, RefreshMode, Scene};

/// A playing room with a mirror sphere ahead, whose middle reflects the +Z wall, and probe 0
/// asked once and shown.
fn mirror(r: &mut Renderer) -> Scene {
    let mut scene = realtime(RefreshMode::ViaScripting);
    wall(&mut scene, 0.6);
    let chrome = MaterialAsset {
        base_color: [1.0; 3],
        metallic: 1.0,
        roughness: 0.0,
        ..MaterialAsset::default()
    };
    scene.materials.insert("white".into(), chrome);
    let ball = scene.world.find_by_name("Cube").expect("the room's cube");
    let (v, i) = rusty_components::mesh::primitives::generate_sphere(0.5, 32, 32);
    scene
        .world
        .set_mesh(ball, Some(MeshComponent::new("Sphere", v, i)));
    scene
        .world
        .set_material(ball, Some(MaterialComponent::new("white")));
    scene.set_playing(true);
    scene.reflection_probes.request_render(0).unwrap();
    frame(r, &scene);
    scene
}

/// The +Z wall's red.
fn wall(scene: &mut Scene, red: f32) {
    let material = MaterialAsset {
        base_color: [0.0; 3],
        emissive: [red, 0.0, red],
        ..MaterialAsset::default()
    };
    scene.materials.insert("PosZ_mat".into(), material);
}

/// Draws at `time` and reads the sphere's middle pixel's red.
fn middle(r: &mut Renderer, scene: &mut Scene, time: f32) -> u8 {
    scene.ui_time = time;
    let mut view = RenderView::offscreen(&r.device, OFFSCREEN_FORMAT, 33, 33);
    let out = view.color_target_view().unwrap();
    let eye = Camera::new(Vec3::ZERO, -90.0, 0.0);
    r.render(&mut view, scene, &eye, &out, false);
    let target = view.color_target().unwrap();
    readback::read_texture_rgba8(&r.device, &r.queue, target, 33, 33)[(16 * 33 + 16) * 4]
}

/// How much of the old cube still shows.
fn old_weight(r: &Renderer) -> f32 {
    r.reflection_probes.uniforms()[0].fade[1]
}

#[test]
fn gpu_a_finished_update_fades_in_over_the_fade_time() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let mut scene = mirror(&mut r);
    let old = middle(&mut r, &mut scene, 0.0);
    wall(&mut scene, 0.0);
    let id = scene.reflection_probes.request_render(0).unwrap();
    let start = middle(&mut r, &mut scene, 0.0);
    assert!(scene.reflection_probes.renders.is_finished(id));
    assert_eq!((old_weight(&r), start), (1.0, old), "the old cube still");
    let half = middle(&mut r, &mut scene, 0.25);
    assert_eq!(old_weight(&r), 0.5);
    let new = middle(&mut r, &mut scene, 0.5);
    assert_eq!(old_weight(&r), 0.0);
    assert!(
        new + 20 < half && half + 20 < old,
        "old {old}, half {half}, new {new}"
    );
}

#[test]
fn gpu_a_zero_fade_time_and_an_every_frame_unsliced_probe_swap_at_once() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let mut scene = mirror(&mut r);
    scene.reflection_probes.edit(0, |p| p.fade_time = 0.0);
    scene.reflection_probes.request_render(0).unwrap();
    frame(&mut r, &scene);
    assert_eq!(old_weight(&r), 0.0, "fadeTime 0");
    scene.reflection_probes.edit(0, |p| {
        (p.fade_time, p.refresh_mode) = (0.5, RefreshMode::EveryFrame);
    });
    frame(&mut r, &scene);
    assert_eq!(old_weight(&r), 0.0, "every frame, unsliced");
}

#[test]
fn gpu_a_probe_with_room_for_one_cube_updates_over_it() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    r.reflection_probes.force_uncompressed();
    let mut scene = mirror(&mut r);
    // A fallback and the probe the eye is in are kept past any budget; 1 MiB then holds the
    // realtime probe's one 64-texel cube beside them, not two.
    let cube = crate::ibl::reflection_probes::gpu_tests::cube_file("one_slot.ktx2", 64, 1);
    let set = &mut scene.reflection_probes;
    for fallback in [true, false] {
        let i = set.add(Vec3::ZERO, Vec3::splat(0.1));
        set.set_cubemap(i, cube.clone());
        set.edit(i, |p| p.fallback = fallback);
    }
    set.move_probe(0, Vec3::new(0.0, 0.0, -20.0));
    set.edit(0, |p| p.resolution = Some(64));
    scene.lighting_settings.reflections.budget_mb = 1;
    let id = scene.reflection_probes.request_render(0).unwrap();
    frame(&mut r, &scene);
    assert!(scene.reflection_probes.renders.is_finished(id));
    let [shown, _] = r.realtime_probes.keys(0);
    assert!(!r.realtime_probes.live(0).expect("realtime").paired);
    assert!(
        r.realtime_probes.ready(&shown),
        "written over the one it has"
    );
    assert_eq!(r.realtime_probes.fading(&shown), None);
}
