//! A probe's `mode` and `refreshMode` drive its updates through the frame (`Renderer::render`).

use glam::Vec3;

use super::room_tests::{lit_room, read_slot, RES};
use crate::ibl::faces::CubemapFace;
use crate::{RenderView, Renderer, OFFSCREEN_FORMAT};
use rusty_scene::{Camera, ProbeMode, RefreshMode, Scene, TimeSlicing};

/// A frame with room for a whole `NoTimeSlicing` update.
pub(super) fn frame(r: &mut Renderer, scene: &Scene) {
    r.quality.realtime_reflection_probes.faces_per_frame = 7;
    draw(r, scene);
}

pub(super) fn draw(r: &mut Renderer, scene: &Scene) {
    let mut view = RenderView::offscreen(&r.device, OFFSCREEN_FORMAT, 16, 16);
    let out = view.color_target_view().unwrap();
    let eye = Camera::new(Vec3::ZERO, -90.0, 0.0);
    r.render(&mut view, scene, &eye, &out, false);
}

/// Probe 0 made realtime in the lit room, each update whole in its frame.
pub(super) fn realtime(refresh: RefreshMode) -> Scene {
    let mut scene = lit_room();
    scene.reflection_probes.edit(0, |p| {
        (p.mode, p.refresh_mode) = (ProbeMode::Realtime, refresh);
        p.time_slicing = TimeSlicing::NoTimeSlicing;
    });
    scene
}

/// A realtime copy of probe 0, in its place: its index.
pub(super) fn realtime_at(scene: &mut Scene, refresh: RefreshMode) -> usize {
    let set = &mut scene.reflection_probes;
    let mut probe = set.probes[0].clone();
    probe.id = Default::default();
    set.probes.push(probe);
    let i = set.len() - 1;
    set.edit(i, |p| {
        (p.mode, p.refresh_mode) = (ProbeMode::Realtime, refresh);
        p.time_slicing = TimeSlicing::NoTimeSlicing;
    });
    i
}

pub(super) fn lamp_off(scene: &mut Scene) {
    let lamp = scene.find_entity_by_name("Lamp").unwrap();
    scene.world.set_light(lamp, None);
}

/// Probe `index`'s cube as shown: its lamp face's mean, or `None` while it shows nothing.
pub(super) fn shown(r: &Renderer, index: usize) -> Option<f32> {
    let [key, _] = r.realtime_probes.keys(index);
    if !r.realtime_probes.ready(&key) {
        return None;
    }
    let slot = r.reflection_probes.slot(&key, RES).expect("resident");
    Some(lamp_face(&read_slot(r, slot, 0)))
}

/// The -Z face's mean: it looks at the white cube the lamp lights, past the glowing walls.
pub(super) fn lamp_face(faces: &[Vec<Vec3>]) -> f32 {
    let face = &faces[CubemapFace::NegZ as usize];
    face.iter()
        .map(|t| t.dot(Vec3::splat(1.0 / 3.0)))
        .sum::<f32>()
        / face.len() as f32
}

/// About half the drop measured on lavapipe (5.74 lit, 5.48 dark).
pub(super) const DARKER: f32 = 0.98;

#[test]
fn gpu_an_every_frame_probe_shows_a_lamp_switched_off_at_its_next_render() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let mut scene = realtime(RefreshMode::EveryFrame);
    frame(&mut r, &scene);
    let lit = shown(&r, 0).expect("it rendered in its first frame");
    lamp_off(&mut scene);
    frame(&mut r, &scene);
    let dark = shown(&r, 0).expect("still shown");
    assert!(dark < lit * DARKER, "lamp off {dark} < lamp on {lit}");
}

#[test]
fn gpu_an_on_awake_probe_renders_once_until_it_wakes_again() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let mut scene = realtime(RefreshMode::OnAwake);
    frame(&mut r, &scene);
    let lit = shown(&r, 0).expect("it rendered when it turned realtime");
    lamp_off(&mut scene);
    for _ in 0..2 {
        frame(&mut r, &scene);
        assert_eq!(shown(&r, 0), Some(lit), "no render after the first");
    }
    scene.set_playing(true);
    frame(&mut r, &scene);
    let dark = shown(&r, 0).expect("still shown");
    assert!(dark < lit * DARKER, "Play woke it: {dark} < {lit}");
}

#[test]
fn gpu_a_via_scripting_probe_renders_only_when_asked_and_says_when_it_shows() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let mut scene = realtime(RefreshMode::ViaScripting);
    frame(&mut r, &scene);
    assert_eq!(shown(&r, 0), None, "nothing until a script asks");
    let set = &scene.reflection_probes;
    let id = set.request_render(0).expect("a realtime probe");
    assert!(!set.renders.is_finished(id), "queued, not rendered");
    frame(&mut r, &scene);
    assert!(scene.reflection_probes.renders.is_finished(id));
    let lit = shown(&r, 0).expect("its cube shows once finished");
    lamp_off(&mut scene);
    frame(&mut r, &scene);
    assert_eq!(shown(&r, 0), Some(lit), "no render without a request");
    let again = scene.reflection_probes.request_render(0).unwrap();
    assert!(again > id && !scene.reflection_probes.renders.is_finished(again));
    frame(&mut r, &scene);
    assert!(scene.reflection_probes.renders.is_finished(again));
    let dark = shown(&r, 0).unwrap();
    assert!(dark < lit * DARKER, "the asked render: {dark} < {lit}");
}

/// Uncompressed: no BC6H encoder to build.
pub(super) fn uncompressed() -> Option<Renderer> {
    let mut r = crate::test_gpu::headless_or_skip(RES, RES)?;
    r.reflection_probes.force_uncompressed();
    Some(r)
}
