use crate::settings::quality::{LampAtlas, QualityPresets, ShadowQuality};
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
fn every_seed_sizes_the_atlas_itself_and_low_is_half_of_medium() {
    let of = |name: &str| {
        let s = QualityPresets::default().values(Some(name)).shadows;
        assert_eq!(s.lamp_atlas_resolution, LampAtlas::Auto, "{name}");
        let scale = s.sun_distance_scale;
        (s.active, s.sun_resolution, scale, s.lamp_distance)
    };
    assert_eq!(of("Low"), (true, 512, 0.5, 30.0));
    assert_eq!(of("Medium"), (true, 1024, 1.0, 60.0));
    assert_eq!(of("High"), (true, 1024, 1.0, 100.0));
}

#[test]
fn a_preset_names_one_shadow_value_and_keeps_the_rest() {
    let patch = json!({ "shadows": { "lamp_atlas_resolution": 8192 } });
    let low = QualityPresets::default().edited("Low", &patch).unwrap();
    let seeded = QualityPresets::default().values(Some("Low")).shadows;
    let want = ShadowQuality {
        lamp_atlas_resolution: LampAtlas::Side(8192),
        ..seeded
    };
    assert_eq!(low.values.shadows, want);
}

#[test]
fn the_lamps_atlas_is_auto_or_a_number_in_a_script_and_a_file() {
    let presets = QualityPresets::default();
    let set = |value: serde_json::Value| {
        let patch = json!({ "shadows": { "lamp_atlas_resolution": value } });
        presets.edited("Low", &patch)
    };
    let by_hand = set(json!(1024)).unwrap();
    let atlas = by_hand.values.shadows.lamp_atlas_resolution;
    assert_eq!(atlas, LampAtlas::Side(1024));
    let file = serde_json::to_value(&by_hand).unwrap();
    assert_eq!(file["shadows"]["lamp_atlas_resolution"], json!(1024));

    let auto = set(json!("auto")).unwrap();
    let file = serde_json::to_value(&auto).unwrap();
    assert_eq!(file["shadows"]["lamp_atlas_resolution"], json!("auto"));
    let back: crate::settings::quality::QualityPreset = serde_json::from_value(file).unwrap();
    assert_eq!(back, auto);

    for wrong in [json!("Auto "), json!(true), json!(null), json!([1024])] {
        let said = set(wrong).unwrap_err();
        assert!(said.contains("want \"auto\" or a number"), "{said}");
    }
    let said = set(json!(1000)).unwrap_err();
    assert!(said.contains("want \"auto\" or a power of two"), "{said}");
}
