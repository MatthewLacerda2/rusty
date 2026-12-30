//! The shaders as a release build loads them, without wgpu's check of each ray query.

use glam::Vec3;

use super::gpu_tests::{apart, eyes, faces, renderer, Rays};
use super::pipeline::UNTRACKED;
use crate::rays::probe::trace_tops;
use crate::rays::trace_gpu_tests::level_with;

#[test]
fn gpu_untracked_queries_hit_what_tracked_ones_hit() {
    let Some(mut r) = renderer() else {
        return;
    };
    let scene = faces();
    r.extract_scene(&scene);
    let hits = [false, true].map(|untracked| {
        UNTRACKED.set(untracked);
        trace_tops(&mut r, &scene, &eyes(4000), true)
    });
    UNTRACKED.set(false);
    let met = hits[0].iter().filter(|h| h.0.is_some()).count();
    assert!(met > 1000 && met < 3900, "hits and misses: {met}");
    assert_eq!(apart(&hits), 0);
}

/// `ray` with each part of it, in turn, no number a ray may have.
fn unsound((o, d, reach): (Vec3, Vec3, f32)) -> Rays {
    let mut rays = vec![(o, d, f32::NAN), (o, d, -1.0)];
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        for axis in 0..3 {
            let with = |mut v: Vec3| {
                v[axis] = bad;
                v
            };
            rays.extend([(with(o), d, reach), (o, with(d), reach)]);
        }
    }
    rays
}

#[test]
fn gpu_an_unsound_ray_misses() {
    let Some(mut r) = renderer() else {
        return;
    };
    // Down on a mover, and on the floor beside it.
    let sound =
        [Vec3::new(-3.0, 5.0, 0.0), Vec3::new(-0.75, 5.0, -0.75)].map(|o| (o, Vec3::NEG_Y, 10.0));
    let scene = level_with(true);
    r.extract_scene(&scene);
    for untracked in [false, true] {
        UNTRACKED.set(untracked);
        let hits = trace_tops(&mut r, &scene, &sound.to_vec(), true);
        assert!(hits.iter().all(|h| h.0.is_some() && h.1), "{hits:?}");
        let rays: Rays = sound.into_iter().flat_map(unsound).collect();
        let hits = trace_tops(&mut r, &scene, &rays, true);
        UNTRACKED.set(false);
        for (ray, hit) in rays.iter().zip(hits) {
            assert_eq!(hit, (None, false), "{ray:?}, untracked: {untracked}");
        }
    }
}
