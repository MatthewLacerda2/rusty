mod fade;

pub use fade::{Sky, SkyFade, MOST_SKIES};

use glam::Vec3;
use serde::{Deserialize, Serialize};

use crate::Sh9;

/// A half float's largest: what a sky texel holds at most, and the brightest a frame draws.
const BRIGHTEST: f32 = 65504.0;

/// Over the panorama alone, as Unity's *Skybox/Panoramic*: the procedural sky has its own look.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SkyboxSettings {
    pub exposure: f32,
    /// Degrees about Y, the way a `Transform`'s yaw turns.
    pub rotation: f32,
    pub tint: Vec3,
}

impl Default for SkyboxSettings {
    fn default() -> Self {
        Self {
            exposure: 1.0,
            rotation: 0.0,
            tint: Vec3::ONE,
        }
    }
}

impl SkyboxSettings {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// What a texel is multiplied by. Finite, so a black texel stays black.
    pub fn gain(&self) -> Vec3 {
        (self.tint * self.exposure).min(Vec3::splat(BRIGHTEST))
    }

    /// The rotation in turns, `0..1`: what the panorama's `u` moves by.
    pub fn turn(&self) -> f32 {
        (self.rotation / 360.0).rem_euclid(1.0)
    }

    /// The light of a panorama projected at the defaults, under these.
    pub fn lit(&self, panorama: &Sh9) -> Sh9 {
        let mut sh = match self.rotation == 0.0 {
            true => *panorama,
            false => panorama.turned(self.rotation.to_radians()),
        };
        let gain = self.gain();
        for c in &mut sh.coeffs {
            *c = (Vec3::from(*c) * gain).to_array();
        }
        sh
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_defaults_change_no_bit() {
        let s = SkyboxSettings::default();
        assert_eq!((s.gain(), s.turn()), (Vec3::ONE, 0.0));
        for dir in crate::lighting::probe_fill::fibonacci_sphere(64) {
            let mut sh = Sh9::zero();
            sh.add_sample(dir, Vec3::new(0.1, 7.0, 900.0), 0.37);
            assert_eq!(s.lit(&sh), sh);
        }
    }

    #[test]
    fn a_huge_exposure_stays_finite() {
        let s = SkyboxSettings {
            exposure: f32::MAX,
            tint: Vec3::new(2.0, 0.0, 1.0),
            ..SkyboxSettings::default()
        };
        assert_eq!(s.gain(), Vec3::new(BRIGHTEST, 0.0, BRIGHTEST));
    }
}
