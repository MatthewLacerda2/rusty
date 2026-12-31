//! The `Skybox` source's light: the sky a scene draws, projected into L2 SH on the CPU (Unity's
//! ambient probe) at intensity 1. Derived, never saved; each source is memoised, a panorama at the
//! default `SkyboxSettings`, which turn and scale its light with no new projection.

mod panorama;
mod procedural;

use glam::Vec3;

use crate::{Scene, Sh9, SkySettings, SkyboxSettings};

pub(crate) use panorama::decodes_srgb;
pub use panorama::AMBIENT_TEXEL_CAP;
pub(super) use panorama::{is_projected, prepare};

pub(super) fn sky_radiance(scene: &Scene, color: Vec3) -> Sh9 {
    if !scene.sky_fades() {
        return light((&scene.skybox_path, &scene.skybox), (&scene.sky, color));
    }
    let mut sum = Sh9::zero();
    for (sky, weight) in scene.drawn_skies() {
        let sh = light((&sky.path, &sky.look), (&sky.procedural, sky.ambient));
        for (s, c) in sum.coeffs.iter_mut().zip(sh.coeffs) {
            *s = (Vec3::from(*s) + Vec3::from(c) * weight).to_array();
        }
    }
    sum
}

fn light((path, look): (&str, &SkyboxSettings), (sky, color): (&SkySettings, Vec3)) -> Sh9 {
    if !path.is_empty() {
        if let Some(sh) = panorama::radiance(path) {
            return look.lit(&sh);
        }
    }
    procedural::radiance(sky, color)
}

#[cfg(test)]
mod look_tests;
#[cfg(test)]
mod tests;

pub use procedural::sky_color as procedural_sky_color;
