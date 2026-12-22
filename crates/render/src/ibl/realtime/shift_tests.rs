//! A cube and an update follow their probe when the probes shift.

use glam::Vec3;

use super::mode_tests::{frame, lamp_off, realtime, realtime_at, shown, uncompressed, DARKER};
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
