use glam::Vec3;

use super::super::gpu_tests::{offscreen, shot};
use super::gpu_tests::{auto_or_skip, eye, plain, why};
use crate::Renderer;
use rusty_core::frame_stats::CullWhy;
use rusty_lighting::occlusion::test_level::block;

/// Megabytes copied over themselves: work the GPU is still at when the next frames are recorded.
fn burden(r: &Renderer) {
    let usage = wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST;
    let size = 64 << 20;
    let [a, b] = [0, 1].map(|_| {
        r.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size,
            usage,
            mapped_at_creation: false,
        })
    });
    let mut encoder = r.device.create_command_encoder(&Default::default());
    for _ in 0..40 {
        encoder.copy_buffer_to_buffer(&a, 0, &b, 0, size);
    }
    r.queue.submit([encoder.finish()]);
}

/// Whether the machine keeps up changes no frame: a read lands on its fixed one.
#[test]
fn gpu_the_frames_culled_do_not_depend_on_when_the_gpu_finishes() {
    let Some(mut r) = auto_or_skip() else {
        return;
    };
    let scene = plain(true);
    let mut run = |busy: bool| -> Vec<_> {
        let mut view = offscreen(&r);
        let out = view.color_target_view().unwrap();
        let mut frame = |k: u32| {
            if busy && k == 1 {
                burden(&r);
            }
            r.render(&mut view, &scene, &eye(k as f32), &out, false);
            if !busy {
                r.wait_idle();
            }
            (r.occlusion_cameras.clone(), r.frame_counters.triangles)
        };
        (0..10).map(&mut frame).collect()
    };
    let (idle, busy) = (run(false), run(true));
    assert_eq!(idle[1].0[0].why, CullWhy::Trial);
    assert!(idle == busy, "{idle:#?} {busy:#?}");
}

/// What the camera drew before it stopped culling says nothing of the view it tries.
#[test]
fn gpu_a_trial_judges_the_view_and_not_what_was_seen_long_before() {
    let Some(mut r) = auto_or_skip() else {
        return;
    };
    let (mut scene, mut view) = (plain(true), offscreen(&r));
    let (lo, hi) = (Vec3::new(-20.0, -20.0, 5.0), Vec3::new(20.0, 20.0, 5.2));
    let screen = block(&mut scene, "Screen", lo, hi);
    for _ in 0..8 {
        shot(&mut r, &mut view, &scene, &eye(0.0));
    }
    assert_eq!(why(&r), CullWhy::HidesEnough);
    scene.world.transform_mut(screen).unwrap().position.y += 500.0;
    let mut cam = eye(0.0);
    cam.use_occlusion_culling = false;
    shot(&mut r, &mut view, &scene, &cam);
    let mut whys = Vec::new();
    for _ in 0..4 {
        shot(&mut r, &mut view, &scene, &eye(0.0));
        whys.push(why(&r));
    }
    let on = [CullWhy::Trial, CullWhy::HidesEnough];
    assert_eq!([whys[0], whys[3]], on, "{whys:?}");
}

/// A glance away leaves a read in flight, which the trial on the way back must not wait for.
#[test]
fn gpu_a_glance_away_costs_a_culling_camera_one_trial() {
    let Some(mut r) = auto_or_skip() else {
        return;
    };
    let (scene, mut view) = (plain(true), offscreen(&r));
    let mut look = |yaw: f32, frames: usize| -> Vec<_> {
        let mut frame = || {
            shot(&mut r, &mut view, &scene, &eye(yaw));
            why(&r)
        };
        (0..frames).map(|_| frame()).collect()
    };
    for held in 8..11 {
        assert_eq!(look(0.0, held).last(), Some(&CullWhy::HidesEnough));
        assert_eq!(look(180.0, 2)[1], CullWhy::FewTriangles);
        let whys = look(0.0, 6);
        assert_eq!(whys[1], CullWhy::Trial, "{whys:?}");
        assert_eq!(whys[4..], [CullWhy::HidesEnough; 2], "{whys:?}");
    }
}
