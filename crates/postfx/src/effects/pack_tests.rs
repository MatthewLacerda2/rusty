use super::EffectCx;
use crate::fixture::own;
use crate::params::PostSource;
use rusty_components::PostProcessingComponent;
use rusty_core::settings::graphics_options::{GraphicsOption, GraphicsOptions};
use rusty_core::settings::GraphicsSettings;

fn source(vc: &PostProcessingComponent) -> PostSource<'_> {
    PostSource {
        camera: None,
        volume: Some(vc),
    }
}

fn packed(vc: &PostProcessingComponent, graphics: GraphicsSettings, effect: &str) -> Vec<[f32; 4]> {
    let cx = EffectCx {
        post: source(vc),
        graphics,
        full: true,
    };
    slots_of(&cx, effect)
}

fn slots_of(cx: &EffectCx, effect: &str) -> Vec<[f32; 4]> {
    let all = own().composite_slots(cx);
    (own().composite())
        .iter()
        .filter(|p| p.effect.name == effect)
        .flat_map(|p| all[p.offset..p.offset + p.function.slots].to_vec())
        .collect()
}

fn vc() -> PostProcessingComponent {
    let mut vc = rusty_scene::create::default_post_processing();
    (vc.bloom.intensity, vc.bloom.threshold) = (2.0, 0.7);
    vc.exposure.fixed_ev = 1.5;
    vc
}

fn high() -> GraphicsSettings {
    Default::default()
}

fn forbidding(option: GraphicsOption) -> GraphicsSettings {
    let mut options = GraphicsOptions::default();
    options.set(option, false);
    GraphicsSettings {
        options,
        ..Default::default()
    }
}

#[test]
fn the_volumes_knobs_reach_their_effects_slots() {
    let on = vc();
    let medium = Default::default();
    assert_eq!(packed(&on, medium, "exposure"), [[1.5, 0.0, 0.0, 0.0]]);
    assert_eq!(packed(&on, medium, "bloom"), [[2.0, 0.0, 0.0, 1.0]]);
}

#[test]
fn lens_effects_pack_when_on_and_zero_when_off_or_forbidden() {
    let mut on = vc();
    on.vignette.active = true;
    on.vignette.center = [0.25, 0.75];
    on.chromatic_aberration.active = true;
    on.film_grain.active = true;
    let low = Default::default();
    let vignette = packed(&on, low, "vignette");
    assert_eq!(vignette, [[0.3, 0.2, 0.25, 0.75], [0.0; 4]]);
    assert_eq!(
        packed(&on, low, "chromatic_aberration"),
        [[0.3, 0.0, 0.0, 0.0]]
    );
    assert_eq!(packed(&on, low, "film_grain"), [[0.3, 0.8, 0.0, 0.0]]);
    for (option, effect) in [
        (GraphicsOption::Vignette, "vignette"),
        (GraphicsOption::ChromaticAberration, "chromatic_aberration"),
        (GraphicsOption::FilmGrain, "film_grain"),
    ] {
        let slots = packed(&on, forbidding(option), effect);
        assert_eq!(slots[0][0], 0.0, "{option:?} forbidden");
    }
    let off = vc();
    for effect in ["vignette", "chromatic_aberration", "film_grain"] {
        assert_eq!(packed(&off, high(), effect)[0][0], 0.0, "{effect} off");
    }
}

#[test]
fn lens_knobs_are_clamped_when_packed() {
    let mut on = vc();
    (on.vignette.active, on.vignette.intensity) = (true, 5.0);
    (on.vignette.smoothness, on.vignette.color) = (0.0, [2.0, -1.0, 0.5]);
    let ca = &mut on.chromatic_aberration;
    (ca.active, ca.intensity) = (true, -1.0);
    (on.film_grain.active, on.film_grain.intensity) = (true, 3.0);
    on.film_grain.response = -2.0;
    let min = rusty_components::Vignette::MIN_SMOOTHNESS;
    let vignette = packed(&on, high(), "vignette");
    assert_eq!(vignette, [[1.0, min, 0.5, 0.5], [1.0, 0.0, 0.5, 0.0]]);
    assert_eq!(packed(&on, high(), "chromatic_aberration")[0][0], 0.0);
    assert_eq!(packed(&on, high(), "film_grain"), [[1.0, 0.0, 0.0, 0.0]]);
}

#[test]
fn a_display_only_view_drops_the_lens_effects() {
    let mut on = vc();
    on.vignette.active = true;
    on.chromatic_aberration.active = true;
    on.film_grain.active = true;
    let mut cx = EffectCx {
        post: source(&on),
        graphics: high(),
        full: true,
    };
    let effects = ["vignette", "chromatic_aberration", "film_grain"];
    assert!(effects.iter().all(|e| slots_of(&cx, e)[0][0] > 0.0));
    cx.full = false;
    assert!(effects.iter().all(|e| slots_of(&cx, e)[0][0] == 0.0));
}
