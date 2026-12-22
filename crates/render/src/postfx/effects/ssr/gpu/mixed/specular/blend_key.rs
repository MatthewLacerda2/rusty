//! A hit's probe blends are redone only when what a blend reads changed: an `EveryFrame`
//! realtime probe, its cube remade each frame, and a tweened `intensity` redo nothing; a
//! volume moved does.

use super::{cube, green_probe, probed, reading, METAL};
use rusty_scene::{ProbeMode, RefreshMode, TimeSlicing};

#[test]
fn gpu_mixed_hit_blends_skip_an_every_frame_probe_and_follow_its_volume() {
    let Some(mut r) = super::super::super::fixture::renderer() else {
        return;
    };
    let mut scene = cube(METAL, |_| {});
    probed(&mut scene, &green_probe());
    scene.reflection_probes.edit(0, |p| {
        (p.mode, p.refresh_mode) = (ProbeMode::Realtime, RefreshMode::EveryFrame);
        p.resolution = Some(8);
        p.time_slicing = TimeSlicing::NoTimeSlicing;
    });
    // Room for the whole update, so the probe shows from the first frame.
    r.quality.realtime_reflection_probes.faces_per_frame = 7;
    reading(&mut r, "an every-frame probe", &scene);
    let builds = r.ssr_probe_builds();
    scene.reflection_probes.edit(0, |p| p.intensity = 2.0);
    reading(&mut r, "its intensity tweened", &scene);
    assert_eq!(r.ssr_probe_builds(), builds, "nothing a blend reads moved");
    scene.reflection_probes.edit(0, |p| p.box_max.x += 1.0);
    reading(&mut r, "its volume grown", &scene);
    assert_eq!(r.ssr_probe_builds(), builds + 1, "the volume moved");
}
