//! The bake's GPU tree hits what `lighting`'s CPU rays hit, at the same distance, and skips the
//! triangles they skip: an unseen one for a bounce, a non-blocking one for a shadow.

use crate::bake::device::device_or_skip;
use glam::{Vec2, Vec3};

use super::probe::{trace, Answer};
use super::BakeTree;
use rusty_components::ShadowCasting;
use rusty_lighting::lightmap::{cast, triangles, BakeMesh, BakeRun, BakeScene};

/// One quad, one run.
pub(super) fn quad(c: [Vec3; 4], casting: ShadowCasting, albedo: f32) -> BakeMesh {
    let n = (c[1] - c[0]).cross(c[2] - c[0]).normalize();
    BakeMesh {
        positions: c.to_vec(),
        normals: vec![n; 4],
        lightmap_uvs: vec![Vec2::ZERO; 4],
        indices: vec![0, 1, 2, 0, 2, 3],
        runs: vec![BakeRun {
            end: 6,
            albedo: Vec3::splat(albedo),
            emissive: Vec3::ZERO,
            occludes: true,
            two_sided: false,
            ..Default::default()
        }],
        cast_shadows: casting,
        ..Default::default()
    }
}

/// A box's six faces about `centre`, inward when `inward`.
fn cube(centre: Vec3, half: f32, inward: bool) -> Vec<BakeMesh> {
    let mut faces = Vec::new();
    for axis in 0..3 {
        for sign in [-1.0f32, 1.0] {
            let n = Vec3::AXES[axis] * sign;
            let (u, v) = (Vec3::AXES[(axis + 1) % 3], Vec3::AXES[(axis + 2) % 3]);
            let (u, v) = if (sign > 0.0) == inward {
                (v, u)
            } else {
                (u, v)
            };
            let at = |a: f32, b: f32| centre + (n + u * a + v * b) * half;
            let c = [at(-1.0, -1.0), at(1.0, -1.0), at(1.0, 1.0), at(-1.0, 1.0)];
            faces.push(quad(c, ShadowCasting::On, 0.5));
        }
    }
    faces
}

pub(super) fn room() -> BakeScene {
    let mut meshes = cube(Vec3::ZERO, 4.0, true);
    meshes.extend(cube(Vec3::new(1.0, -3.0, 0.5), 1.0, false));
    let card = |x: f32, casting| {
        let c = [-1.5, 1.5].map(|y| Vec3::new(x, y, -1.5));
        quad(
            [c[0], c[0] + Vec3::Z * 3.0, c[1] + Vec3::Z * 3.0, c[1]],
            casting,
            0.8,
        )
    };
    meshes.push(card(-1.0, ShadowCasting::ShadowsOnly));
    meshes.push(card(-2.0, ShadowCasting::Off));
    BakeScene {
        meshes,
        ..Default::default()
    }
}

/// Seeded rays from inside the room, some ending short of every wall, some starting late.
fn rays(n: usize) -> Vec<(Vec3, Vec3, f32, f32)> {
    let mut state = 0x9e37_79b9_u32;
    let mut next = move || {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        state as f32 / u32::MAX as f32
    };
    let mut out = Vec::new();
    while out.len() < n {
        let o = Vec3::new(next(), next(), next()) * 7.0 - 3.5;
        let d = Vec3::new(next(), next(), next()) * 2.0 - 1.0;
        if d.length_squared() < 0.01 {
            continue;
        }
        let t_min = if next() < 0.2 { next() } else { 1e-4 };
        out.push((o, d.normalize(), t_min, 1.0 + next() * 10.0));
    }
    out
}

#[test]
fn gpu_the_bake_tree_hits_what_the_cpu_rays_hit() {
    let Some(r) = device_or_skip() else {
        return;
    };
    let scene = room();
    let soup = triangles(&scene);
    let rays = rays(4000);
    let cpu = cast(&scene, &rays);
    let gpu = trace(&r, &BakeTree::build(&scene), &rays);
    let unseen = |a: &Answer| a.0.is_some_and(|(t, _)| !soup[t].seen);
    assert!(
        !cpu.iter().chain(&gpu).any(unseen),
        "a bounce never stops at an unseen triangle"
    );
    let (mut ties, mut split) = (0, 0);
    for (ray, (ours, theirs)) in rays.iter().zip(cpu.iter().zip(&gpu)) {
        split += usize::from(ours.1 != ours.2);
        match (ours.0, theirs.0) {
            (Some((a, ta)), Some((b, tb))) => {
                assert!(
                    (ta - tb).abs() <= 1e-4 * ta.max(1.0),
                    "{ray:?}: {ta} vs {tb}"
                );
                ties += usize::from(a != b);
            }
            (a, b) => assert_eq!(a.is_some(), b.is_some(), "{ray:?}: {a:?} vs {b:?}"),
        }
        assert_eq!(
            (ours.1, ours.2),
            (theirs.1, theirs.2),
            "{ray:?}: blocked, hidden"
        );
    }
    // Two triangles meeting on an edge are both at the ray's distance there.
    assert!(ties <= 8, "{ties} edge ties of {} rays", rays.len());
    assert!(
        split > 50,
        "the flagged cards stand alone in the way of {split} rays"
    );
}
