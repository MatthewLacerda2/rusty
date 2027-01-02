//! What a level's change leaves alone, from one frame to the next.

use glam::Vec3;

use super::fixture::{ball, balls, eye, shot, sphere, view, FULL, SIDE};
use crate::motion::gpu_fixture as motion;
use crate::test_gpu::headless_or_skip;

#[test]
fn gpu_a_walk_takes_each_level_once_and_a_sway_at_the_border_none() {
    let Some(mut r) = headless_or_skip(SIDE, SIDE) else {
        return;
    };
    let (scene, _) = balls(&[Vec3::ZERO]);
    let mut view = view(&r);
    let mut saved = |z: f32| {
        let (_, c) = shot(&mut r, &mut view, (&scene, &eye(z)), 1.0);
        c.mesh_lod_triangles_saved
    };
    let changes = |seen: &[u64]| seen.windows(2).filter(|w| w[0] != w[1]).count();
    let steps: Vec<f32> = (0..60).map(|i| 1.0 + 50.0 * 0.92f32.powi(i)).collect();
    let walk: Vec<u64> = steps.iter().map(|&z| saved(z)).collect();
    let levels = sphere().lods.unwrap().levels.len();
    assert!(walk.iter().rev().is_sorted(), "only ever finer: {walk:?}");
    assert_eq!(walk[59], 0, "full at the end");
    assert!((3..=levels).contains(&changes(&walk)), "{walk:?}");
    // Out again: the metres the coarsest level drawn is taken at, to a step.
    let out: Vec<u64> = steps.iter().rev().map(|&z| saved(z)).collect();
    let taken = out.windows(2).rposition(|w| w[0] != w[1]).unwrap() + 1;
    let taken = steps[59 - taken] - 1.0;
    let sway = |i: u32| 1.0 + taken * if i.is_multiple_of(2) { 1.03 } else { 0.87 };
    let swayed: Vec<u64> = (0..60).map(|i| saved(sway(i))).collect();
    assert_eq!(changes(&swayed), 0, "{swayed:?}");
    assert!(swayed[0] > 0 && swayed[0] < FULL);
}

#[test]
fn gpu_a_still_camera_remakes_nothing_for_its_levels() {
    let Some(mut r) = headless_or_skip(SIDE, SIDE) else {
        return;
    };
    let at: Vec<Vec3> = (0..40)
        .map(|i| Vec3::X * (i % 8) as f32 - Vec3::Z * i as f32)
        .collect();
    let (mut scene, ids) = balls(&at);
    ids.iter().step_by(2).for_each(|&id| {
        scene.world.set_static(id, true);
    });
    let mut still = |threshold| {
        let mut view = view(&r);
        for z in [30.0, 12.0, 10.0, 10.0] {
            shot(&mut r, &mut view, (&scene, &eye(z)), threshold);
        }
        shot(&mut r, &mut view, (&scene, &eye(10.0)), threshold).1
    };
    let (full, coarse) = (still(0.0), still(1.0));
    assert!(coarse.mesh_lod_draws > 20, "{coarse:?}");
    assert_eq!(coarse.ops.lists_remade, 0);
    let written = (coarse.render_extracted, coarse.render_posed);
    assert_eq!(written, (0, 0));
    assert_eq!(coarse.ops.buffer_writes, full.ops.buffer_writes);
}

#[test]
fn gpu_an_object_changing_level_keeps_its_motion_and_the_history() {
    let Some(mut r) = motion::renderer() else {
        return;
    };
    let (mut scene, _) = motion::scene(true);
    let id = ball(&mut scene, &sphere(), -Vec3::Z * 5.0);
    let (mut view, cam) = (motion::view(&r), motion::eye(0.0));
    let mut saved = Vec::new();
    for (i, threshold) in [0.0, 0.0, 1.0, 1.0, 0.0].into_iter().enumerate() {
        r.quality.mesh_lod_threshold = threshold;
        scene.world.transform_mut(id).unwrap().position.x = 0.1 * i as f32;
        let drawn = motion::render(&mut r, &mut view, &scene, &cam).expect("motion blur on");
        if i > 0 {
            let to = Vec3::new(0.1 * i as f32, 0.0, -4.0);
            let step = motion::project(&cam, to) - motion::project(&cam, to - Vec3::X * 0.1);
            let got = drawn.at_ndc(motion::project(&cam, to));
            assert!(
                step.x > 0.01 && (got - step).length() < 0.005,
                "{i}: {got}, not {step}"
            );
            assert!(!view.post_fx.motion.history.cut());
        }
        saved.push(r.frame_counters.mesh_lod_triangles_saved > 0);
    }
    assert_eq!(saved, [false, false, true, true, false]);
}
