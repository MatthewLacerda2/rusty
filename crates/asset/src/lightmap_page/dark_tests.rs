//! Near-black light through the CPU encoder that baked cubes and lightmap pages share.

use glam::Vec3;

use super::{bc6h_level, bc6h_texels};

/// The smallest half float.
const TINIEST: f32 = 1.0 / (1 << 24) as f32;
const EDGE: u32 = 16;
/// The most a channel may be off, linear light.
const NEAR: f32 = 1e-5;

/// `(name, texel at t)`, `t` 0 to 1 across the level.
const LEVELS: [(&str, fn(f32) -> Vec3); 6] = [
    ("black", |_| Vec3::ZERO),
    ("one channel at the smallest half", |_| Vec3::X * TINIEST),
    ("a grey ramp", |t| Vec3::splat(1e-3 * t)),
    ("a tinted ramp", |t| Vec3::new(1.0, 0.1, 0.01) * 1e-3 * t),
    ("under 2^-14", |_| Vec3::new(2e-5, 5e-5, 1e-5)),
    ("dim", |_| Vec3::new(1e-3, 4e-4, 2e-4)),
];

#[test]
fn near_black_light_comes_back_near_black() {
    for (name, texel) in LEVELS {
        let at = |i: u32| texel((i % EDGE) as f32 / (EDGE - 1) as f32);
        let given: Vec<Vec3> = (0..EDGE * EDGE).map(at).collect();
        let back = bc6h_texels(EDGE, &bc6h_level(EDGE, &given, 1));
        let brightest = given.iter().map(|c| c.max_element()).fold(0.0, f32::max);
        for (want, got) in given.iter().zip(&back) {
            let off = (*want - *got).abs().max_element();
            assert!(off < NEAR, "{name}: {want} -> {got}");
            assert!(got.max_element() < brightest + NEAR, "{name}: {got}");
        }
    }
}
