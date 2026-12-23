//! A closed pane tints on both faces however thin or far, one surface once.

use glam::{EulerRot, Quat, Vec2, Vec3};

use super::super::input::BakeMesh;
use super::super::pane_tests::{pane, scene};
use super::Rays;

/// Of white light, past one face.
const ONCE: f32 = 0.6;

fn white(mut m: BakeMesh) -> BakeMesh {
    m.runs[0].albedo = Vec3::ONE;
    m
}

/// A closed glass box between two corners, its triangles facing out.
fn slab(lo: Vec3, hi: Vec3) -> BakeMesh {
    let corner = |i: u32| {
        let pick = |bit: u32, a: f32, b: f32| if i & bit == 0 { a } else { b };
        Vec3::new(
            pick(1, lo.x, hi.x),
            pick(2, lo.y, hi.y),
            pick(4, lo.z, hi.z),
        )
    };
    let quads = [
        [0, 1, 5, 4],
        [2, 6, 7, 3],
        [0, 2, 3, 1],
        [4, 5, 7, 6],
        [0, 4, 6, 2],
        [1, 3, 7, 5],
    ];
    let split = |[a, b, c, d]: [u32; 4]| [a, b, c, a, c, d];
    let mut m = white(pane(0.0, 0.4, false));
    m.positions = (0..8).map(corner).collect();
    m.normals = vec![Vec3::Y; 8];
    m.lightmap_uvs = vec![Vec2::ZERO; 8];
    m.indices = quads.into_iter().flat_map(split).collect();
    m.runs[0].end = m.indices.len() as u32;
    m
}

fn past(m: BakeMesh, from: Vec3, to: Vec3) -> f32 {
    let rays = Rays::of(&scene(vec![m], Vec::new(), 0.0));
    let along = to - from;
    let range = (1e-4, 2.0 * along.length());
    rays.reaching(0, from, along.normalize(), range).x
}

fn close(got: f32, want: f32, what: &str) {
    assert!((got - want).abs() < 1e-5, "{what}: {got} vs {want}");
}

#[test]
fn a_thin_closed_pane_tints_twice_from_near_and_from_far() {
    for thick in [0.0005, 0.006] {
        let glass = || slab(Vec3::new(-1.0, 0.0, -1.0), Vec3::new(1.0, thick, 1.0));
        for away in [0.5, 3.0, 8.0, 60.0] {
            // Through the diagonal its two triangles share, beside it, and at a slant.
            for (at, slant) in [(0.0, 0.0), (0.3, 0.0), (0.0, 0.4), (0.3, 1.0)] {
                let to = Vec3::new(at, 0.0, 0.0);
                let from = to + Vec3::new(slant, -1.0, 0.2 * slant) * away;
                let what = format!("{thick} thick, {away} away, at {at}, slant {slant}");
                close(past(glass(), from, to), ONCE * ONCE, &what);
            }
        }
    }
}

/// In through the bottom and out of the side half a millimetre on.
#[test]
fn a_ray_across_a_panes_edge_meets_both_its_faces() {
    let glass = slab(Vec3::splat(-1.0), Vec3::new(1.0, 0.006, 1.0));
    let to = Vec3::new(0.9998, -1.0, 0.3);
    let from = to - Vec3::new(1.0, 2.0, 0.0);
    close(past(glass, from, to), ONCE * ONCE, "edge");
}

/// Two triangles meeting at a diagonal, folded along it by `fold`, `reversed` laid on itself.
fn leaf(at: Vec3, fold: f32, reversed: bool) -> BakeMesh {
    let turn = Quat::from_euler(EulerRot::XYZ, 0.7, 0.4, 0.2);
    let corners = [
        Vec3::new(-2.0, 0.0, -2.0),
        Vec3::new(2.0, fold, -2.0),
        Vec3::new(2.0, 0.0, 2.0),
        Vec3::new(-2.0, fold, 2.0),
    ];
    let mut m = white(pane(0.0, 0.4, false));
    m.positions = corners.map(|p| at + turn * p).to_vec();
    if reversed {
        m.indices.extend([0, 2, 1, 0, 3, 2]);
        m.runs[0].end = 12;
    }
    m
}

/// Far from the origin and grazing, rounding parts two hits of one place the most. A ray may slip
/// between two triangles.
#[test]
fn one_surface_never_tints_twice() {
    for at in [Vec3::ZERO, Vec3::new(211.3, 37.7, -318.9)] {
        for (fold, reversed) in [(0.0, false), (0.0, true), (0.2, false)] {
            let m = leaf(at, fold, reversed);
            let rays = Rays::of(&scene(vec![m.clone()], Vec::new(), 0.0));
            let normal = (m.positions[1] - m.positions[0])
                .cross(m.positions[2] - m.positions[0])
                .normalize();
            let side = (m.positions[1] - m.positions[3]).normalize();
            let mut met = 0;
            for i in 0..600 {
                let along = 0.1 + 0.8 * i as f32 / 600.0;
                let aside = if i % 3 == 0 { 0.4 } else { 0.0 };
                let to = m.positions[0].lerp(m.positions[2], along) + side * aside;
                let slant = [0.0, 2.0, 12.0][i / 3 % 3];
                let from = to + (normal + side * slant).normalize() * [0.7, 9.0, 40.0][i / 9 % 3];
                let dir = (to - from).normalize();
                let got = rays.reaching(0, from, dir, (1e-4, 100.0)).x;
                let what = format!("at {at}, fold {fold}, reversed {reversed}, ray {i}");
                assert!(got > ONCE - 1e-5, "{what}: {got}");
                met += usize::from(got < 0.99);
            }
            assert!(met > 500, "{met} met it");
        }
    }
}
