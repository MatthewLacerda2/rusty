use glam::Vec3;

use crate::fixture::Stage;
use rusty_scene::{ProbeMode, Scene};

/// Texels.
const FACE: u32 = 16;

#[test]
fn gpu_forty_fading_probes_each_keep_two_cubes() {
    let Some(mut r) = Stage::uncompressed() else {
        return;
    };
    let mut scene = Scene::new();
    for k in 0..40 {
        let set = &mut scene.reflection_probes;
        let i = set.add(Vec3::X * 4.0 * k as f32, Vec3::ONE);
        set.edit(i, |p| {
            (p.resolution, p.mode) = (Some(FACE), ProbeMode::Realtime);
            p.fade_time = 0.5;
        });
    }
    r.realtime_probes
        .follow(&scene, &scene.reflection_candidates());
    r.update_reflection_probes(&scene, Vec3::ZERO);
    let mut slots = Vec::new();
    for k in 0..40 {
        assert!(r.realtime_probes.live[k].paired, "probe {k}");
        for key in r.realtime_probes.keys(k) {
            slots.push(r.reflection_probes.slot(&key, FACE).expect("resident"));
        }
    }
    slots.sort_unstable();
    slots.dedup();
    assert_eq!(slots.len(), 80, "a slot of its own each");
}
