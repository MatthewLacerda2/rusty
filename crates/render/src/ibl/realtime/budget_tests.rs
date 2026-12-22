//! The preset's budget over several probes: the cap, who goes first, and the toggle off.

use glam::Vec3;

use super::mode_tests::{draw, frame, realtime, realtime_at, shown, uncompressed};
use crate::Renderer;
use rusty_scene::{RefreshMode, Scene};

/// Three `ViaScripting` probes: 0 at the eye, 1 and 2 farther off, 2 the farthest.
fn three() -> Scene {
    let mut scene = realtime(RefreshMode::ViaScripting);
    for x in [1.0, 2.0] {
        let i = realtime_at(&mut scene, RefreshMode::ViaScripting);
        scene
            .reflection_probes
            .move_probe(i, Vec3::new(x * 4.0, 0.0, 0.0));
        scene.reflection_probes.edit(i, |p| {
            (p.box_min, p.box_max) = (p.position - 1.0, p.position + 1.0)
        });
    }
    scene
}

fn ask(scene: &Scene, probe: usize) -> u32 {
    scene.reflection_probes.request_render(probe).unwrap()
}

/// Draws until every id finished: the order they did, checking each frame's faces and waits.
fn order(r: &mut Renderer, scene: &Scene, ids: &[u32], budget: u32) -> Vec<usize> {
    let mut done = Vec::new();
    for _ in 0..60 {
        r.quality.realtime_reflection_probes.faces_per_frame = budget;
        draw(r, scene);
        let faces = r.frame_counters.realtime_probe_faces;
        assert!(faces <= budget, "{faces} faces over {budget}");
        let finished = |i: &usize| scene.reflection_probes.renders.is_finished(ids[*i]);
        let new: Vec<usize> = (0..ids.len())
            .filter(|i| finished(i) && !done.contains(i))
            .collect();
        done.extend(new);
        if done.len() == ids.len() {
            break;
        }
    }
    done
}

#[test]
fn gpu_one_face_a_frame_serves_the_longest_due_then_the_nearest() {
    let Some(mut r) = uncompressed() else {
        return;
    };
    let scene = three();
    let tied: Vec<u32> = [2, 0, 1].map(|p| ask(&scene, p)).to_vec();
    assert_eq!(order(&mut r, &scene, &tied, 1), [1, 2, 0], "nearer first");
    let first = ask(&scene, 2);
    r.quality.realtime_reflection_probes.faces_per_frame = 1;
    draw(&mut r, &scene);
    assert_eq!(r.frame_counters.realtime_probes_waiting, 0);
    let second = ask(&scene, 1);
    draw(&mut r, &scene);
    assert_eq!(r.frame_counters.realtime_probes_waiting, 1, "1 waits for 2");
    let third = ask(&scene, 0);
    let ids = [third, second, first];
    assert_eq!(
        order(&mut r, &scene, &ids, 1),
        [2, 1, 0],
        "longest due first"
    );
}

#[test]
fn gpu_an_inactive_budget_renders_nothing_and_keeps_the_cubes() {
    let Some(mut r) = uncompressed() else {
        return;
    };
    let scene = three();
    ask(&scene, 0);
    frame(&mut r, &scene);
    let kept = shown(&r, 0).expect("rendered while on");
    r.quality.realtime_reflection_probes.active = false;
    let id = ask(&scene, 0);
    ask(&scene, 1);
    for _ in 0..3 {
        draw(&mut r, &scene);
        assert_eq!(r.frame_counters.realtime_probe_faces, 0);
        assert_eq!(r.frame_counters.realtime_probes_waiting, 2);
    }
    assert!(!scene.reflection_probes.renders.is_finished(id));
    assert_eq!(shown(&r, 0), Some(kept), "the last cube it finished");
    assert_eq!(shown(&r, 1), None, "never finished one: the sky");
}

#[test]
fn gpu_a_probe_with_no_room_among_the_cubes_is_not_counted_waiting() {
    let Some(mut r) = uncompressed() else {
        return;
    };
    let mut scene = three();
    // Past a zero budget only the nearest is kept.
    scene.lighting_settings.reflections.budget_mb = 0;
    frame(&mut r, &scene);
    ask(&scene, 0);
    ask(&scene, 2);
    frame(&mut r, &scene);
    let c = r.frame_counters;
    assert_eq!((c.realtime_probes_waiting, c.history_passes), (0, 0));
}
