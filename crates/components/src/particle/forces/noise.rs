//! Curl noise from an integer-hashed value-noise potential: arithmetic only, so the sim's
//! result is the same on every run. The curl of a potential has no divergence, so particles
//! swirl and never gather. `particles_step.wgsl`'s `curl` is its twin.

use glam::{IVec3, UVec3, Vec3};

use super::field::NOISE_MAX_COORD;

/// Three independent values in `[-1, 1]` for a lattice corner (PCG3D).
fn corner(cell: IVec3) -> Vec3 {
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
    // 24 bits, which an f32 holds exactly.
    (v >> 8_u32).as_vec3() * (2.0 / 16_777_215.0) - Vec3::ONE
}

/// The curl of the three-component potential at `q`.
fn curl_at(q: Vec3) -> Vec3 {
    let floor = q.floor();
    let f = q - floor;
    let cell = floor.as_ivec3();
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let du = f * f * 30.0 * (f * (f - 2.0) + 1.0);
    // Partial derivatives of the three potentials along x, y and z.
    let (mut dx, mut dy, mut dz) = (Vec3::ZERO, Vec3::ZERO, Vec3::ZERO);
    for i in 0..8 {
        let at = IVec3::new(i & 1, (i >> 1) & 1, (i >> 2) & 1);
        let value = corner(cell.wrapping_add(at));
        let near = at.cmpeq(IVec3::ZERO);
        let w = Vec3::select(near.into(), Vec3::ONE - u, u);
        let dw = Vec3::select(near.into(), -du, du);
        dx += value * (dw.x * w.y * w.z);
        dy += value * (w.x * dw.y * w.z);
        dz += value * (w.x * w.y * dw.z);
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
