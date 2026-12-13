//! How far two maps' light lies apart, as a share of the first's brightest texel.

use glam::Vec3;
use rusty_core::color::luminance;
use rusty_lighting::lightmap::TexelLight;

#[derive(Clone, Copy, Debug)]
pub struct Gap {
    /// The light's luminance: mean and worst texel.
    pub mean: f32,
    pub worst: f32,
    /// Its direction's distance, over the same peak.
    pub dir: f32,
    /// Texels whose shadowmask channel 0 differs.
    pub masks: usize,
}

/// The direct half's gap.
pub fn gap(want: &[TexelLight], got: &[TexelLight]) -> Gap {
    gap_by(want, got, |t| (t.direct, t.direct_dir))
}

/// The indirect half's gap.
pub fn indirect_gap(want: &[TexelLight], got: &[TexelLight]) -> Gap {
    gap_by(want, got, |t| (t.indirect, t.indirect_dir))
}

fn gap_by(want: &[TexelLight], got: &[TexelLight], half: fn(&TexelLight) -> (Vec3, Vec3)) -> Gap {
    assert_eq!(want.len(), got.len());
    // A dark map's gap is in absolute terms: anything `got` lights is a miss.
    let peak = (want.iter().map(|t| luminance(half(t).0)))
        .fold(0.0, f32::max)
        .max(f32::MIN_POSITIVE);
    let pairs = || want.iter().zip(got);
    let lum =
        |(a, b): (&TexelLight, &TexelLight)| (luminance(half(a).0) - luminance(half(b).0)).abs();
    let dir = |(a, b): (&TexelLight, &TexelLight)| (half(a).1 - half(b).1).length();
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
