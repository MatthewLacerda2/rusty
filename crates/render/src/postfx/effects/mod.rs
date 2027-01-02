//! Every post effect: the simple ones from [`rusty_postfx`], and those drawn with the renderer.

pub(crate) use rusty_postfx::effects::*;

use std::sync::LazyLock;

mod passes;
pub(crate) use passes::Passes;

// sorted: one module per effect drawn with the renderer itself
pub(crate) mod ssil;
pub(crate) mod ssr;
pub(crate) mod surface_cache;
pub(crate) mod taa;
pub(crate) mod volumetric_fog;

pub(crate) static CORE_EFFECTS: &[PostEffect] = &[
    // sorted: one row per effect drawn with the renderer itself
    ssil::EFFECT,
    ssr::EFFECT,
    surface_cache::EFFECT,
    taa::EFFECT,
    volumetric_fog::EFFECT,
];

pub(crate) fn all() -> &'static Effects {
    static ALL: LazyLock<Effects> = LazyLock::new(|| Effects::with(CORE_EFFECTS));
    &ALL
}

// sorted: what a simple effect keeps here, mostly its tests that need a whole renderer
pub(crate) mod bloom;
#[cfg(test)]
mod custom_effects;
#[cfg(test)]
pub(crate) mod depth_of_field;
#[cfg(test)]
mod exposure;
#[cfg(test)]
mod lens_flare;
#[cfg(test)]
pub(crate) mod motion_blur;

#[cfg(test)]
mod chain_size_tests;
#[cfg(test)]
mod pack_tests;
#[cfg(test)]
mod tests;
