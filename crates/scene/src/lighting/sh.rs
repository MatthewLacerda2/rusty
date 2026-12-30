//! L2 real SH in (l, m) order: 0 is l=0, 1–3 l=1 (m −1..1), 4–8 l=2 (m −2..2), as
//! `lighting/sh.wgsl`'s `sh_basis`: change the two together.

use glam::Vec3;
use serde::{Deserialize, Serialize};

const SH_COEFFS: usize = 9;

fn sh_basis(dir: Vec3) -> [f32; SH_COEFFS] {
    let d = dir.normalize_or_zero();
    let (x, y, z) = (d.x, d.y, d.z);
    [
        // ½√(1/π), √(3/4π), √(15/4π), ½√(5/4π) and ¼√(15/π): the normalized polynomials.
        0.282_094_8,
        -0.488_602_5 * y,
        0.488_602_5 * z,
        -0.488_602_5 * x,
        1.092_548_4 * x * y,
        -1.092_548_4 * y * z,
        0.315_391_57 * (3.0 * z * z - 1.0),
        -1.092_548_4 * x * z,
        0.546_274_2 * (x * x - y * y),
    ]
}

/// Ramamoorthi & Hanrahan's per-band cosine convolution (π, 2π/3, π/4): stored radiance
/// read back as irradiance.
const COSINE_LOBE: [f32; SH_COEFFS] = {
    let a0 = std::f32::consts::PI;
    let a1 = 2.094_395_2;
    let a2 = std::f32::consts::FRAC_PI_4;
    [a0, a1, a1, a1, a2, a2, a2, a2, a2]
};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sh9 {
    pub coeffs: [[f32; 3]; SH_COEFFS],
}

impl Default for Sh9 {
    fn default() -> Self {
        Self {
            coeffs: [[0.0; 3]; SH_COEFFS],
        }
    }
}

impl Sh9 {
    pub fn zero() -> Self {
        Self::default()
    }

    pub fn add_sample(&mut self, dir: Vec3, rgb: Vec3, weight: f32) {
        let basis = sh_basis(dir);
        for (coeff, b) in self.coeffs.iter_mut().zip(basis) {
            coeff[0] += rgb.x * b * weight;
            coeff[1] += rgb.y * b * weight;
            coeff[2] += rgb.z * b * weight;
        }
    }

    pub fn accumulate(&mut self, other: &Sh9) {
        for (a, b) in self.coeffs.iter_mut().zip(other.coeffs) {
            for c in 0..3 {
                a[c] += b[c];
            }
        }
    }

    /// Clamped non-negative, since SH rings below zero; mirrors the shader's `eval_sh`.
    pub fn eval(&self, normal: Vec3) -> Vec3 {
        let basis = sh_basis(normal);
        let mut out = Vec3::ZERO;
        for i in 0..SH_COEFFS {
            let c = Vec3::from(self.coeffs[i]);
            out += c * basis[i] * COSINE_LOBE[i];
        }
        out.max(Vec3::ZERO)
    }

    /// No convolution and no clamp: what a ray escaping toward `dir` sees.
    pub fn eval_radiance(&self, dir: Vec3) -> Vec3 {
        let basis = sh_basis(dir);
        (0..SH_COEFFS).fold(Vec3::ZERO, |out, i| {
            out + Vec3::from(self.coeffs[i]) * basis[i]
        })
    }

    /// The coefficients a shader shades `eval / π` with in one dot product.
    pub fn convolved_over_pi(&self) -> Sh9 {
        let mut out = *self;
        for (c, a) in out.coeffs.iter_mut().zip(COSINE_LOBE) {
            *c = (Vec3::from(*c) * (a / std::f32::consts::PI)).to_array();
        }
        out
    }

    pub fn scaled(&self, k: f32) -> Sh9 {
        let mut out = *self;
        for c in &mut out.coeffs {
            *c = (Vec3::from(*c) * k).to_array();
        }
        out
    }

    /// As `Quat::from_rotation_y`.
    pub fn turned(&self, angle: f32) -> Sh9 {
        // x² - z² and 2xz turn by twice the angle, 3y² - 1 not at all.
        const ROOT3: f32 = 1.732_050_8;
        let ((s, c), (s2, c2)) = (angle.sin_cos(), (2.0 * angle).sin_cos());
        let k = self.coeffs.map(Vec3::from);
        let (zz, xz, xy) = (k[6] / ROOT3, k[7], k[8]);
        let axial = (zz + xy) * -0.5;
        let (p, q) = (xy * 0.5 - zz * 1.5, -xz);
        let (p, q) = (p * c2 + q * s2, q * c2 - p * s2);
        let mut out = k;
        (out[2], out[3]) = (k[2] * c + k[3] * s, k[3] * c - k[2] * s);
        (out[4], out[5]) = (k[4] * c - k[5] * s, k[5] * c + k[4] * s);
        out[6] = (axial + p) * (-0.5 * ROOT3);
        out[7] = -q;
        out[8] = (p - axial * 3.0) * 0.5;
        Sh9 {
            coeffs: out.map(|c| c.to_array()),
        }
    }

    pub fn band_scaled(&self, bands: [f32; 3]) -> Sh9 {
        let mut out = *self;
        for (i, c) in out.coeffs.iter_mut().enumerate() {
            let band = match i {
                0 => 0,
                1..=3 => 1,
                _ => 2,
            };
            *c = (Vec3::from(*c) * bands[band]).to_array();
        }
        out
    }

    pub fn lerp(a: &Sh9, b: &Sh9, t: f32) -> Sh9 {
        let mut out = Sh9::zero();
        for i in 0..SH_COEFFS {
            for c in 0..3 {
                out.coeffs[i][c] = a.coeffs[i][c] + (b.coeffs[i][c] - a.coeffs[i][c]) * t;
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constant_radiance_is_flat() {
        let mut sh = Sh9::zero();
        let dirs = sphere_dirs();
        let w = 4.0 * std::f32::consts::PI / dirs.len() as f32;
        for d in &dirs {
            sh.add_sample(*d, Vec3::ONE, w);
        }
        let up = sh.eval(Vec3::Y);
        let side = sh.eval(Vec3::X);
        assert!(
            (up.x - side.x).abs() < 0.05,
            "flat field varied: {up} vs {side}"
        );
        assert!(up.x > 0.0);
    }

    #[test]
    fn directional_is_brighter_toward_source() {
        let mut sh = Sh9::zero();
        sh.add_sample(Vec3::Y, Vec3::splat(10.0), 1.0);
        let toward = sh.eval(Vec3::Y).x;
        let away = sh.eval(Vec3::NEG_Y).x;
        assert!(toward > away, "expected {toward} > {away}");
    }

    #[test]
    fn a_turn_about_y_turns_every_band() {
        let samples = [
            (Vec3::new(0.8, 0.3, -0.2), Vec3::new(3.0, 0.5, 1.0)),
            (Vec3::new(-0.1, -0.6, 0.9), Vec3::new(0.2, 2.0, 0.7)),
        ];
        for degrees in [30.0f32, 90.0, 217.0, -45.0] {
            let turn = glam::Quat::from_rotation_y(degrees.to_radians());
            let (mut still, mut want) = (Sh9::zero(), Sh9::zero());
            for (dir, rgb) in samples {
                still.add_sample(dir, rgb, 1.0);
                want.add_sample(turn * dir, rgb, 1.0);
            }
            let got = still.turned(degrees.to_radians());
            for (g, w) in got.coeffs.iter().zip(want.coeffs) {
                let (g, w) = (Vec3::from(*g), Vec3::from(w));
                assert!(g.abs_diff_eq(w, 1e-5), "{degrees}: {g} vs {w}");
            }
        }
    }

    fn sphere_dirs() -> Vec<Vec3> {
        crate::lighting::probe_fill::fibonacci_sphere(512)
    }
}
