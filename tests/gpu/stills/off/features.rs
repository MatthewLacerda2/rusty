//! One row per feature that switches off: how to configure it loudly, on or off.

use rusty::components::{CameraComponent, DofMode, ExposureMode, PostProcessingComponent};
use rusty::core::settings::graphics_options::GraphicsOption;

type Set = fn(&mut PostProcessingComponent, &mut CameraComponent, bool);

pub(super) struct Feature {
    pub name: &'static str,
    pub option: Option<GraphicsOption>,
    /// Whether it draws passes or holds targets of its own, so the counts show it on.
    pub own_work: bool,
    pub set: Set,
    /// What it draws from, on in all three views.
    pub needs: fn(&mut PostProcessingComponent),
}

/// A volume and a camera that never had any feature: the defaults, with those on by default
/// turned off and no knob touched.
pub(super) fn neutral() -> (PostProcessingComponent, CameraComponent) {
    let mut volume = PostProcessingComponent::default();
    (volume.bloom.active, volume.ssr.active, volume.ssao.active) = (false, false, false);
    let camera = CameraComponent {
        motion_blur_active: false,
        fxaa_active: false,
        ..Default::default()
    };
    (volume, camera)
}

const fn row(
    name: &'static str,
    option: Option<GraphicsOption>,
    own_work: bool,
    set: Set,
) -> Feature {
    Feature {
        name,
        option,
        own_work,
        set,
        needs: |_| {},
    }
}

use GraphicsOption as O;

pub(super) const FEATURES: &[Feature] = &[
    row("bloom", Some(O::Bloom), true, |v, _, on| {
        (v.bloom.active, v.bloom.intensity) = (on, 2.0);
    }),
    row(
        "chromatic_aberration",
        Some(O::ChromaticAberration),
        false,
        |v, _, on| {
            v.chromatic_aberration.active = on;
        },
    ),
    row("depth_of_field", Some(O::DepthOfField), true, |v, _, on| {
        v.depth_of_field.mode = if on { DofMode::Bokeh } else { DofMode::Off };
        v.depth_of_field.focus_distance = 2.0;
    }),
    row("exposure", None, true, |v, _, on| {
        v.exposure.mode = if on {
            ExposureMode::Automatic
        } else {
            ExposureMode::Fixed
        };
        v.exposure.automatic.compensation = 2.0;
    }),
    row("film_grain", Some(O::FilmGrain), false, |v, _, on| {
        v.film_grain.active = on
    }),
    row("fxaa", Some(O::Fxaa), true, |_, c, on| c.fxaa_active = on),
    Feature {
        // It flares what bloom blurs.
        needs: |v| v.bloom.active = true,
        ..row("lens_flare", Some(O::LensFlare), true, |v, _, on| {
            (v.lens_flare.active, v.lens_flare.intensity) = (on, 2.0);
        })
    },
    row("motion_blur", Some(O::MotionBlur), true, |_, c, on| {
        c.motion_blur_active = on
    }),
    row("ssao", Some(O::Ssao), true, |v, _, on| {
        (v.ssao.active, v.ssao.intensity) = (on, 2.0);
    }),
    row("ssil", Some(O::Ssil), true, |v, _, on| {
        (v.ssil.active, v.ssil.bounces) = (on, 2);
    }),
    row("ssr", Some(O::Ssr), true, |v, _, on| {
        (v.ssr.active, v.ssr.min_smoothness) = (on, 0.0);
    }),
    row("surface_cache", Some(O::SurfaceCache), true, |v, _, on| {
        v.surface_cache.active = on;
    }),
    row("taa", Some(O::Taa), true, |_, c, on| c.taa_active = on),
    row("vignette", Some(O::Vignette), false, |v, _, on| {
        v.vignette.active = on
    }),
    row(
        "volumetric_fog",
        Some(O::VolumetricFog),
        true,
        |v, _, on| {
            v.volumetric_fog.active = on;
        },
    ),
];

#[test]
fn every_effect_of_the_volume_and_option_of_the_player_has_a_row() {
    let volume = serde_json::to_value(PostProcessingComponent::default()).unwrap();
    let listed = |name: &str| FEATURES.iter().any(|f| f.name == name);
    // No switch of their own: their neutral value is their absence.
    let neutral_is_off = [
        "active",
        "color_adjustments",
        "color_lookup",
        "custom_effects",
        "lift_gamma_gain",
        "shadows",
        "tonemapping",
        "white_balance",
    ];
    for name in volume.as_object().unwrap().keys() {
        assert!(
            listed(name) || neutral_is_off.contains(&name.as_str()),
            "the volume's `{name}` has no row in tests/gpu/stills/off/features.rs: add one that \
             turns it on and off, so it costs nothing while off"
        );
    }
    for option in GraphicsOption::ALL {
        assert!(
            FEATURES.iter().any(|f| f.option == Some(option)),
            "the player option `{}` has no row in tests/gpu/stills/off/features.rs",
            option.name()
        );
    }
}
