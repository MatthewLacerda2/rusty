use serde_json::json;

use super::*;
use crate::settings::graphics_options::GraphicsOptions;
use crate::settings::quality::QualityPresets;
use crate::settings::render_scale::RenderScaleDefault;
use crate::settings::GraphicsSettings;

fn loaded(storage: &Storage, preset: &str) -> GraphicsSettings {
    let presets = QualityPresets {
        default: Some(preset.to_string()),
        ..Default::default()
    };
    let defaults = (GraphicsOptions::default(), RenderScaleDefault::default());
    GraphicsSettings::load(storage, defaults, &presets)
}

#[test]
fn the_seeded_budgets_double_from_low_to_high() {
    let budgets: Vec<_> = (QualityPresets::default().presets.iter())
        .map(|p| p.values.texture_streaming.budget_mb)
        .collect();
    assert_eq!(budgets, [512, 1024, 2048]);
    assert_eq!(GraphicsSettings::default().texture_budget_mb(), 1024);
}

#[test]
fn a_choice_survives_a_relaunch_and_a_reset_forgets_it() {
    let mut storage = Storage::default();
    let mut live = loaded(&storage, "Medium");
    live.texture_budget = Some(TextureBudget::new(300));
    live.store(&mut storage);
    let relaunched = loaded(&storage, "High");
    assert_eq!(relaunched.texture_budget_mb(), 300, "over any preset");
    assert_eq!(
        relaunched.quality.texture_streaming.budget_mb, 2048,
        "the preset keeps its own"
    );
    live.texture_budget = None;
    live.store(&mut storage);
    assert_eq!(storage.get(GRAPHICS_NAMESPACE, TEXTURE_BUDGET_KEY), None);
    assert_eq!(loaded(&storage, "Low").texture_budget_mb(), 512);
}

#[test]
fn a_bad_saved_value_is_ignored() {
    for bad in [json!("300"), json!(true), json!(63), json!(-1), json!(null)] {
        let mut storage = Storage::default();
        storage.set(GRAPHICS_NAMESPACE, TEXTURE_BUDGET_KEY, bad.clone());
        assert_eq!(TextureBudget::load(&storage), None, "{bad}");
    }
    for (saved, read) in [(json!(64), 64), (json!(1e12), u32::MAX)] {
        let mut storage = Storage::default();
        storage.set(GRAPHICS_NAMESPACE, TEXTURE_BUDGET_KEY, saved);
        assert_eq!(TextureBudget::load(&storage), Some(TextureBudget(read)));
    }
}

#[test]
fn a_scripts_value_is_raised_to_the_floor_and_a_nan_refused() {
    let get = |mb| TextureBudget::from_megabytes(mb).map(TextureBudget::get);
    assert_eq!(get(0.0), Some(64));
    assert_eq!(get(-5.0), Some(64));
    assert_eq!(get(100.9), Some(100));
    assert_eq!(get(f64::INFINITY), Some(u32::MAX));
    assert_eq!(get(f64::NAN), None);
}
