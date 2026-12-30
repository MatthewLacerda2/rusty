//! The shaders as a release build loads them, without wgpu's check of each ray query.

use glam::Vec3;

use super::gpu_tests::{apart, eyes, faces, renderer, Rays};
use super::pipeline::UNTRACKED;
use crate::gpu::shaders::walk;
use crate::rays::probe::{trace_tops, SHADERS};
use crate::rays::trace_gpu_tests::level_with;
use crate::Renderer;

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

/// Down on a mover, and on the floor beside it.
const SOUND: [(Vec3, Vec3, f32); 2] = [
    (Vec3::new(-3.0, 5.0, 0.0), Vec3::NEG_Y, 10.0),
    (Vec3::new(-0.75, 5.0, -0.75), Vec3::NEG_Y, 10.0),
];

fn unsound_rays_miss(r: &mut Renderer, untracked: bool) {
    let scene = level_with(true);
    r.extract_scene(&scene);
    UNTRACKED.set(untracked);
    let hits = trace_tops(r, &scene, &SOUND, true);
    assert!(hits.iter().all(|h| h.0.is_some() && h.1), "{hits:?}");
    let rays: Rays = SOUND.into_iter().flat_map(unsound).collect();
    let hits = trace_tops(r, &scene, &rays, true);
    UNTRACKED.set(false);
    for (ray, hit) in rays.iter().zip(hits) {
        assert_eq!(hit, (None, false), "{ray:?}, untracked: {untracked}");
    }
}

#[test]
fn gpu_an_unsound_ray_misses() {
    let Some(mut r) = renderer() else {
        return;
    };
    for untracked in [false, true] {
        unsound_rays_miss(&mut r, untracked);
    }
}

/// A driver may miss with such a ray by itself, as lavapipe does. So here every ray the shader
/// asks about is one that hits.
#[test]
fn gpu_an_unsound_ray_is_never_asked() {
    let Some(mut r) = renderer() else {
        return;
    };
    let dir = rusty_test_support::temp::dir().join("rusty-3278");
    let base = rusty_shadergen::engine_shader_dir();
    for name in walk(std::path::Path::new(base)) {
        let to = dir.join(&name);
        std::fs::create_dir_all(to.parent().unwrap()).unwrap();
        let mut source = std::fs::read_to_string(format!("{base}/{name}")).unwrap();
        if name == "rt/query.wgsl" {
            let asked = ", t_max, o, d));";
            assert_eq!(source.matches(asked).count(), 2, "both passes' rays");
            let hits = ", 10.0, vec3<f32>(-0.75, 5.0, -0.75), vec3<f32>(0.0, -1.0, 0.0)));";
            source = source.replace(asked, hits);
        }
        std::fs::write(to, source).unwrap();
    }
    SHADERS.set(Some(dir.to_string_lossy().into_owned()));
    unsound_rays_miss(&mut r, true);
    SHADERS.set(None);
    std::fs::remove_dir_all(&dir).ok();
}
