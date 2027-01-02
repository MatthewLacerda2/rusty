use super::effect_runs;
use crate::postfx::effects::all;
use rusty_core::settings::quality::QualityPresets;
use rusty_core::settings::GraphicsSettings;

#[test]
fn every_effect_runs_on_every_preset() {
    for preset in &QualityPresets::default().presets {
        let graphics = GraphicsSettings {
            quality: preset.values,
            ..Default::default()
        };
        for effect in all().iter() {
            assert!(effect_runs(graphics, effect.gate, true), "{}", effect.name);
        }
    }
}
