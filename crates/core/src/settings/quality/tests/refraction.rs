use crate::settings::quality::{QualityPresets, RefractionQuality};
use serde_json::json;

const WILD: [(&str, f64, &str); 5] = [
    ("steps", 0.0, "a whole number from 1 to 256"),
    ("steps", 12.5, "a whole number from 1 to 256"),
    (
        "trace_resolution_divisor",
        5.0,
        "a whole number from 1 to 4",
    ),
    ("ray_length", 0.5, "a number from 1 to 500"),
    ("ray_length", -80.0, "a number from 1 to 500"),
];

#[test]
fn a_refraction_value_out_of_range_is_refused_by_a_script_and_a_file() {
    let presets = QualityPresets::default();
    for (field, value, range) in WILD {
        let patch = json!({ "ray_traced_refraction": { field: value } });
        let edited = presets.edited("High", &patch).unwrap_err();
        let file =
            json!({ "presets": [{ "name": "X", "ray_traced_refraction": { field: value } }] });
        let loaded = serde_json::from_value::<QualityPresets>(file).unwrap_err();
        for said in [edited, loaded.to_string()] {
            let at = format!("ray_traced_refraction.{field}");
            assert!(said.contains(&at) && said.contains(range), "{said}");
        }
    }
}

#[test]
fn a_preset_names_one_refraction_value_and_keeps_the_rest_and_low_traces_a_quarter() {
    let of = |name| {
        let values = QualityPresets::default().values(Some(name));
        values.ray_traced_refraction
    };
    let divisors = ["Low", "Medium", "High"].map(|n| of(n).trace_resolution_divisor);
    assert_eq!(divisors, [4, 2, 2]);
    let patch = json!({ "ray_traced_refraction": { "active": false } });
    let low = QualityPresets::default().edited("Low", &patch).unwrap();
    let want = RefractionQuality {
        active: false,
        ..of("Low")
    };
    assert_eq!(low.values.ray_traced_refraction, want);
}
