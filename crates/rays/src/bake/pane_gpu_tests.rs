//! The shader's `Rays::one_surface`: wherever a ray meets a surface it is tinted once there, and
//! a closed pane twice, as the CPU's.

use crate::bake::device::device_or_skip;
use glam::{EulerRot, Quat, Vec3};

use super::gpu_tests::quad;
use super::probe::trace;
use super::BakeTree;
use rusty_components::ShadowCasting;
use rusty_lighting::lightmap::{cast, BakeMesh, BakeScene, Skin};

const ONCE: f32 = 0.6;

/// Two triangles folded along their diagonal by `fold`.
fn leaf(at: Vec3, fold: f32) -> BakeMesh {
    let turn = Quat::from_euler(EulerRot::XYZ, 0.7, 0.4, 0.2);
    let corner = |x: f32, y: f32, z: f32| at + turn * Vec3::new(x, y, z);
    let corners = [
        corner(-2.0, 0.0, -2.0),
        corner(2.0, fold, -2.0),
        corner(2.0, 0.0, 2.0),
        corner(-2.0, fold, 2.0),
    ];
    let mut m = quad(corners, ShadowCasting::On, 1.0);
    m.runs[0].occludes = false;
    m.runs[0].skin = Skin::Pane {
        opacity: 0.4,
        multiplies: false,
    };
    m
}

/// Its diagonal and beside it, steep and grazing.
fn rays(m: &BakeMesh) -> Vec<(Vec3, Vec3, f32, f32)> {
    let p = &m.positions;
    let normal = (p[1] - p[0]).cross(p[2] - p[0]).normalize();
    let side = (p[1] - p[3]).normalize();
    let one = |i: usize| {
        let aside = if i.is_multiple_of(3) { 0.4 } else { 0.0 };
        let to = p[0].lerp(p[2], 0.1 + 0.8 * i as f32 / 600.0) + side * aside;
        let up = (normal + side * [0.0, 2.0, 12.0][i / 3 % 3]).normalize();
        let from = to + up * [0.7, 9.0, 40.0][i / 9 % 3];
        (from, (to - from).normalize(), 1e-4, 100.0)
    };
    (0..600).map(one).collect()
}

#[test]
fn gpu_a_pane_tints_once_a_surface_as_the_cpus() {
    let Some(r) = device_or_skip() else {
        return;
    };
    for at in [Vec3::ZERO, Vec3::new(211.3, 37.7, -318.9)] {
        for (fold, closed) in [(0.0, false), (0.2, false), (0.0, true)] {
            let one = leaf(at, fold);
            let rays = rays(&one);
            let mut other = one.clone();
            let out = (one.positions[1] - one.positions[0])
                .cross(one.positions[2] - one.positions[0])
                .normalize();
            other.positions.iter_mut().for_each(|p| *p += out * 0.006);
            other.indices.chunks_exact_mut(3).for_each(|t| t.swap(1, 2));
            let meshes = if closed { vec![one, other] } else { vec![one] };
            let scene = BakeScene {
                meshes,
                ..Default::default()
            };
            let gpu = trace(&r, &BakeTree::build(&scene), &rays);
            let want = if closed { ONCE * ONCE } else { ONCE };
            // One may slip between two triangles.
            for (who, answers) in [("CPU", cast(&scene, &rays)), ("GPU", gpu)] {
                let what = format!("{who} at {at}, fold {fold}, closed {closed}");
                let left: Vec<f32> = answers.iter().map(|a| a.3).collect();
                let twice = left.iter().position(|&l| l < want - 1e-5);
                assert_eq!(twice, None, "{what}");
                let met = left.iter().filter(|&&l| l < want + 1e-5).count();
                assert!(met > 500, "{what}: {met}");
            }
        }
    }
}
