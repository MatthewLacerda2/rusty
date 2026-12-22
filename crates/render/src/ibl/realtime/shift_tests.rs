//! A cube and an update follow their probe when the probes shift or the array is rebuilt.

use glam::Vec3;

use super::mode_tests::{frame, lamp_off, realtime, realtime_at, shown, uncompressed, DARKER};
use super::room_tests::RES;
use crate::ibl::reflection_probes::gpu_tests::cube_file;
use crate::Renderer;
use rusty_scene::{RefreshMode, Scene, TimeSlicing};

/// `ViaScripting` probes 0 (at the eye) and 1, both `IndividualFaces` (14 frames).
fn two() -> Scene {
    let mut scene = realtime(RefreshMode::ViaScripting);
    let b = realtime_at(&mut scene, RefreshMode::ViaScripting);
    let set = &mut scene.reflection_probes;
    set.move_probe(b, Vec3::X);
    for i in [0, b] {
        set.edit(i, |p| p.time_slicing = TimeSlicing::IndividualFaces);
    }
    scene
}

fn ask(scene: &Scene, probe: usize) -> u32 {
    scene.reflection_probes.request_render(probe).unwrap()
}

fn frames(r: &mut Renderer, scene: &Scene, n: usize) {
    (0..n).for_each(|_| frame(r, scene));
}

#[test]
fn gpu_a_removed_probe_takes_its_cube_and_the_rest_keep_theirs() {
    let Some(mut r) = uncompressed() else {
        return;
    };
    let mut scene = two();
    ask(&scene, 0);
    frames(&mut r, &scene, 14);
    lamp_off(&mut scene);
    ask(&scene, 1);
    frames(&mut r, &scene, 14);
    let (lit, dark) = (shown(&r, 0).unwrap(), shown(&r, 1).unwrap());
    assert_ne!(lit, dark);
    scene.reflection_probes.remove(0);
    frame(&mut r, &scene);
    assert_eq!(shown(&r, 0), Some(dark));
}

#[test]
fn gpu_an_update_follows_its_probe_to_a_new_index() {
    let Some(mut r) = uncompressed() else {
        return;
    };
    let mut scene = two();
    let b = ask(&scene, 1);
    frames(&mut r, &scene, 5);
    scene.reflection_probes.remove(0);
    frames(&mut r, &scene, 8);
    assert!(!scene.reflection_probes.renders.is_finished(b));
    frame(&mut r, &scene);
    assert!(scene.reflection_probes.renders.is_finished(b), "14 in all");
}

#[test]
fn gpu_a_remove_and_an_add_at_once_do_not_finish_another_probes_render() {
    let Some(mut r) = uncompressed() else {
        return;
    };
    let mut scene = two();
    ask(&scene, 0);
    let b = ask(&scene, 1);
    frames(&mut r, &scene, 5);
    scene.reflection_probes.remove(0);
    realtime_at(&mut scene, RefreshMode::ViaScripting);
    frames(&mut r, &scene, 13);
    assert!(!scene.reflection_probes.renders.is_finished(b));
    frame(&mut r, &scene);
    assert!(
        scene.reflection_probes.renders.is_finished(b),
        "its own 14 frames"
    );
    assert_eq!(shown(&r, 1), None, "the new probe never rendered");
}

#[test]
fn gpu_an_on_awake_update_that_a_count_change_fell_during_renders_again() {
    let Some(mut r) = uncompressed() else {
        return;
    };
    let mut scene = two();
    let set = &mut scene.reflection_probes;
    set.edit(1, |p| p.refresh_mode = RefreshMode::OnAwake);
    // All six faces are in, the lamp face with them.
    frames(&mut r, &scene, 6);
    lamp_off(&mut scene);
    scene.reflection_probes.remove(0);
    frames(&mut r, &scene, 8);
    let stale = shown(&r, 0).expect("the older update finishes");
    frames(&mut r, &scene, 14);
    let fresh = shown(&r, 0).expect("rendered again");
    assert!(fresh < stale * DARKER, "{stale} then {fresh}");
}

/// Probe 0 rendered, the budget then off, and `count` baked probes of `size` added.
fn rebuilt(mut r: Renderer, count: usize, size: u32) {
    let mut scene = realtime(RefreshMode::OnAwake);
    frame(&mut r, &scene);
    let before = shown(&r, 0).expect("rendered");
    let face = r.reflection_probes.face();
    let slots = r.reflection_probes.texture().depth_or_array_layers();
    r.quality.realtime_reflection_probes.active = false;
    let set = &mut scene.reflection_probes;
    for n in 0..count {
        let i = set.add(Vec3::X * n as f32, Vec3::ONE);
        let name = format!("carry_{count}_{size}_{n}.ktx2");
        set.set_cubemap(i, cube_file(&name, size, 1));
    }
    super::mode_tests::draw(&mut r, &scene);
    let now = (
        r.reflection_probes.face(),
        r.reflection_probes.texture().depth_or_array_layers(),
    );
    assert_ne!(now, (face, slots), "the array was rebuilt");
    let after = shown(&r, 0).expect("still shown");
    assert!((after - before).abs() < 0.01, "{before} then {after}");
}

#[test]
fn gpu_a_rebuilt_array_keeps_the_realtime_cubes() {
    for compressed in [false, true] {
        for (count, size) in [(6, RES), (1, RES * 2)] {
            let r = match compressed {
                true => crate::test_gpu::headless_or_skip(RES, RES),
                false => uncompressed(),
            };
            let Some(r) = r else {
                return;
            };
            rebuilt(r, count, size);
        }
    }
}
