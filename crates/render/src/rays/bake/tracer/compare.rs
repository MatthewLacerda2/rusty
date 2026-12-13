//! How far two maps' direct light lie apart, as a share of the first's brightest texel.

use glam::Vec3;
use rusty_core::color::luminance;
use rusty_lighting::lightmap::TexelLight;

#[derive(Clone, Copy, Debug)]
pub struct Gap {
    /// The direct light's luminance: mean and worst texel.
    pub mean: f32,
    pub worst: f32,
    /// `direct_dir`'s distance, over the same peak.
    pub dir: f32,
    /// Texels whose shadowmask channel 0 differs.
    pub masks: usize,
}

pub fn gap(want: &[TexelLight], got: &[TexelLight]) -> Gap {
    assert_eq!(want.len(), got.len());
    let peak = want.iter().map(|t| luminance(t.direct)).fold(0.0, f32::max);
    assert!(peak > 0.0, "the scene is lit");
    let pairs = || want.iter().zip(got);
    let lum =
        |(a, b): (&TexelLight, &TexelLight)| (luminance(a.direct) - luminance(b.direct)).abs();
    let dir = |(a, b): (&TexelLight, &TexelLight)| (a.direct_dir - b.direct_dir).length();
    let worst = |f: &dyn Fn((&TexelLight, &TexelLight)) -> f32| pairs().map(f).fold(0.0, f32::max);
    Gap {
        mean: pairs().map(lum).sum::<f32>() / want.len() as f32 / peak,
        worst: worst(&lum) / peak,
        dir: worst(&dir) / peak,
        masks: pairs().filter(|(a, b)| a.mask.x != b.mask.x).count(),
    }
}

/// Every texel lit or shadowed somewhere, so a match is not a match of two blank maps.
pub fn varied(light: &[TexelLight]) -> bool {
    let lit = light.iter().filter(|t| t.direct != Vec3::ZERO).count();
    lit > light.len() / 4 && lit < light.len()
}
