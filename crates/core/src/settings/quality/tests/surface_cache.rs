use crate::settings::quality::{QualityPresets, SurfaceCacheQuality};
use serde_json::json;

const WILD: [(&str, f64, &str); 6] = [
    ("patch_size", 0.2, "a number from 0.25 to 2"),
    ("patch_size", 2.5, "a number from 0.25 to 2"),
    ("rings", 7.0, "a whole number from 1 to 6"),
    ("rays", -1.0, "a whole number from 1 to 16"),
    ("rays", 2.5, "a whole number from 1 to 16"),
    ("resolution_divisor", 0.0, "a whole number from 1 to 4"),
];

#[test]
fn a_preset_s_value_out_of_range_is_refused_with_the_range_by_a_script_and_a_file() {
    let presets = QualityPresets::default();
    for (field, value, range) in WILD {
        let patch = json!({ "surface_cache": { "high": { field: value } } });
        let edited = presets.edited("High", &patch).unwrap_err();
        let mut preset = patch;
        preset["name"] = "X".into();
        let file = json!({ "presets": [preset] });
        let loaded = serde_json::from_value::<QualityPresets>(file).unwrap_err();
        for said in [edited, loaded.to_string()] {
            let at = format!("surface_cache.high.{field}");
            assert!(said.contains(&at) && said.contains(range), "{said}");
        }
    }
}

#[test]
fn a_preset_names_one_knob_and_keeps_the_rest() {
    let patch = json!({ "surface_cache": { "low": { "patch_size": 2, "rings": 6 } } });
    let low = QualityPresets::default().edited("Medium", &patch).unwrap();
    let low = low.values.surface_cache.low;
    let seeded = QualityPresets::default().values(None).surface_cache.low;
    assert_eq!(
        (low.patch_size, low.rings),
        (2.0, 6),
        "both ends are in range"
    );
    assert_eq!(low.rays, seeded.rays);
}

#[test]
fn no_number_is_not_in_range() {
    assert!(SurfaceCacheQuality::PATCH_SIZE.check(f64::NAN).is_err());
    assert!(SurfaceCacheQuality::RAYS.check(f64::INFINITY).is_err());
}
