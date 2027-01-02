pub use rusty_gpu::uniforms::ReflectionProbeUniform;
use rusty_scene::lighting::sh::Sh9;

/// A test hook: the CPU mirror of `probe_normalisation` in
/// `engine/shaders/lighting/environment.wgsl`; `uniform_tests` holds its constants to the shader's.
#[doc(hidden)]
pub fn normalisation(packed: [[f32; 4]; 3], n: glam::Vec3, baked: f32) -> f32 {
    let flat = packed.as_flattened();
    let sh = Sh9 {
        coeffs: std::array::from_fn(|i| [flat[i]; 3]),
    };
    let stored = sh.eval_radiance(n).x;
    let stored = stored.max(flat[0] * SH_C0 * STORED_FLOOR);
    ((baked + NORMALISE_BIAS) / (stored + NORMALISE_BIAS)).clamp(0.0, 1.0)
}

const STORED_FLOOR: f32 = 0.25;
const NORMALISE_BIAS: f32 = 0.001;
const SH_C0: f32 = 0.282_094_8;

#[cfg(test)]
#[path = "uniform_tests.rs"]
mod uniform_tests;
