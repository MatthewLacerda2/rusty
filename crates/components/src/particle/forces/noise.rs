//! Curl noise of an integer-hashed gradient potential: arithmetic only, so deterministic, and
//! no divergence, so particles never gather. Gradient, not value, noise: the latter is still
//! at every lattice corner. `particles_step.wgsl`'s `curl` is its twin.

use glam::{IVec3, Mat3, UVec3, Vec3};

use super::field::NOISE_MAX_COORD;

/// A lattice corner's gradient for each potential, in `[-1, 1]` (PCG3D).
fn corner(cell: IVec3) -> [Vec3; 3] {
    let mut v = cell
        .as_uvec3()
        .wrapping_mul(UVec3::splat(1_664_525))
        .wrapping_add(UVec3::splat(1_013_904_223));
    let mix = |v: &mut UVec3| {
        v.x = v.x.wrapping_add(v.y.wrapping_mul(v.z));
        v.y = v.y.wrapping_add(v.z.wrapping_mul(v.x));
        v.z = v.z.wrapping_add(v.x.wrapping_mul(v.y));
    };
    mix(&mut v);
    v ^= v >> 16_u32;
    mix(&mut v);
    [gradient(v.x), gradient(v.y), gradient(v.z)]
}

fn gradient(h: u32) -> Vec3 {
    let bits = (UVec3::splat(h) >> UVec3::new(22, 12, 2)) & UVec3::splat(1023);
    bits.as_vec3() * (2.0 / 1023.0) - Vec3::ONE
}

/// The curl of the three-component potential at `q`.
fn curl_at(q: Vec3) -> Vec3 {
    let floor = q.floor();
    let f = q - floor;
    let cell = floor.as_ivec3();
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let du = f * f * 30.0 * (f * (f - 2.0) + 1.0);
    // The potentials' partial derivatives along x, y and z.
    let (mut dx, mut dy, mut dz) = (Vec3::ZERO, Vec3::ZERO, Vec3::ZERO);
    for i in 0..8 {
        let at = IVec3::new(i & 1, (i >> 1) & 1, (i >> 2) & 1);
        let [a, b, c] = corner(cell.wrapping_add(at));
        // Row `n` is potential `n`'s gradient.
        let slopes = Mat3::from_cols(a, b, c).transpose();
        let value = slopes * (f - at.as_vec3());
        let near = at.cmpeq(IVec3::ZERO);
        let w = Vec3::select(near, Vec3::ONE - u, u);
        let dw = Vec3::select(near, -du, du);
        let weight = w.x * w.y * w.z;
        dx += value * (dw.x * w.y * w.z) + slopes.x_axis * weight;
        dy += value * (w.x * dw.y * w.z) + slopes.y_axis * weight;
        dz += value * (w.x * w.y * dw.z) + slopes.z_axis * weight;
    }
    Vec3::new(dy.z - dz.y, dz.x - dx.z, dx.y - dy.x)
}

/// `octaves` of it, each twice as fine and half as strong.
pub(super) fn curl(q: Vec3, octaves: u32) -> Vec3 {
    let mut sum = Vec3::ZERO;
    let (mut scale, mut weight) = (1.0, 1.0);
    for _ in 0..octaves {
        let at = q * scale;
        if at.abs().max_element() < NOISE_MAX_COORD {
            sum += curl_at(at) * weight;
        }
        scale *= 2.0;
        weight *= 0.5;
    }
    sum
}
