//! A probe asked to render (`Reflection.Render`) in `OnAwake` mode renders once, then rests.

use super::mode_tests::{frame, lamp_off, realtime, shown, DARKER};
use super::room_tests::RES;
use rusty_scene::RefreshMode;

#[test]
fn gpu_an_on_awake_probe_asked_to_render_finishes_and_then_rests() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let mut scene = realtime(RefreshMode::OnAwake);
    frame(&mut r, &scene);
    let lit = shown(&r, 0).expect("it rendered when it turned realtime");
    lamp_off(&mut scene);
    let id = scene
        .reflection_probes
        .request_render(0)
        .expect("a realtime probe");
    frame(&mut r, &scene);
    assert!(
        scene.reflection_probes.renders.is_finished(id),
        "the ask finishes"
    );
    let dark = shown(&r, 0).expect("still shown");
    assert!(dark < lit * DARKER, "the asked render: {dark} < {lit}");
    lamp_off(&mut scene);
    frame(&mut r, &scene);
    assert_eq!(shown(&r, 0), Some(dark), "no render after the ask");
}
