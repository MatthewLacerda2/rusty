use crate::settings::quality::{QualityPresets, ShadowQuality};
use serde_json::json;

const WILD: [(&str, f64, &str); 9] = [
    ("sun_resolution", 1000.0, "a power of two from 256 to 4096"),
    ("sun_resolution", 128.0, "a power of two from 256 to 4096"),
    ("sun_resolution", 1024.5, "a power of two from 256 to 4096"),
    (
        "lamp_atlas_resolution",
        0.0,
        "a power of two from 512 to 8192",
    ),
    (
        "lamp_atlas_resolution",
        16384.0,
        "a power of two from 512 to 8192",
    ),
    (
        "lamp_atlas_resolution",
        -2048.0,
        "a power of two from 512 to 8192",
    ),
    ("sun_distance_scale", 0.0, "a number from 0.125 to 4"),
    ("lamp_distance", 0.5, "a number from 1 to 10000"),
    ("lamp_distance", -30.0, "a number from 1 to 10000"),
];

#[test]
fn a_shadow_value_that_cannot_be_drawn_is_refused_by_a_script_and_a_file() {
    let presets = QualityPresets::default();
    for (field, value, range) in WILD {
        let patch = json!({ "shadows": { field: value } });
        let edited = presets.edited("High", &patch).unwrap_err();
        let file = json!({ "presets": [{ "name": "X", "shadows": { field: value } }] });
        let loaded = serde_json::from_value::<QualityPresets>(file).unwrap_err();
        for said in [edited, loaded.to_string()] {
            let at = format!("shadows.{field}");
            assert!(said.contains(&at) && said.contains(range), "{said}");
        }
    }
    let wrong = json!({ "shadows": { "lamp_distance": null } });
    assert!(presets.edited("High", &wrong).is_err());
}

#[test]
fn the_seeds_are_low_half_medium_as_before_and_high_larger() {
    let of = |name: &str| {
        let s = QualityPresets::default().values(Some(name)).shadows;
        let sides = (s.sun_resolution, s.lamp_atlas_resolution);
        (s.active, sides, s.sun_distance_scale, s.lamp_distance)
    };
    assert_eq!(of("Low"), (true, (512, 1024), 0.5, 30.0));
    assert_eq!(of("Medium"), (true, (1024, 2048), 1.0, 60.0));
    assert_eq!(of("High"), (true, (1024, 4096), 1.0, 100.0));
}

#[test]
fn a_preset_names_one_shadow_value_and_keeps_the_rest() {
    let patch = json!({ "shadows": { "lamp_atlas_resolution": 8192 } });
    let low = QualityPresets::default().edited("Low", &patch).unwrap();
    let seeded = QualityPresets::default().values(Some("Low")).shadows;
    let want = ShadowQuality {
        lamp_atlas_resolution: 8192,
        ..seeded
    };
    assert_eq!(low.values.shadows, want);
}
