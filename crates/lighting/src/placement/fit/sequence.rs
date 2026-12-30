//! Even spreads of the whole numbers, in place of a seed.

use glam::Vec3;

// Roberts' R2 and R3 steps: powers of the inverse plastic number and of its 3D kin.
const PLANE: [f64; 2] = [0.754_877_666_246_692_7, 0.569_840_290_998_053_2];
const SPACE: [f64; 3] = [
    0.819_172_513_396_164_4,
    0.671_043_606_703_789_2,
    0.549_700_477_901_970_2,
];

fn step(k: usize, by: f64) -> f32 {
    (0.5 + k as f64 * by).fract() as f32
}

/// Weights of a triangle's second and third corners.
pub(super) fn in_triangle(k: usize) -> (f32, f32) {
    let (u, v) = (step(k, PLANE[0]), step(k, PLANE[1]));
    match u + v > 1.0 {
        true => (1.0 - u, 1.0 - v),
        false => (u, v),
    }
}

pub(super) fn share(k: usize) -> f32 {
    step(k, SPACE[2])
}

/// Even over the sphere, or over the half of it about `normal`.
pub(in crate::placement) fn direction(k: usize, normal: Option<Vec3>) -> Vec3 {
    let (y, turn) = (1.0 - 2.0 * step(k, SPACE[0]), step(k, SPACE[1]));
    let r = (1.0 - y * y).max(0.0).sqrt();
    let (sin, cos) = (turn * std::f32::consts::TAU).sin_cos();
    let d = Vec3::new(r * cos, y, r * sin);
    match normal {
        Some(n) if d.dot(n) < 0.0 => d - 2.0 * d.dot(n) * n,
        _ => d,
    }
}
