use super::tests::options;
use super::*;
use crate::sky::{CloudType, Mix, Name, Weather};
use rusty_core::naming::variant_case::decode;

#[test]
fn a_bad_option_is_refused_by_name() {
    let refused = |change: fn(&mut Options)| {
        let mut bad = options("2026-06-21T12:00:00Z", 32);
        change(&mut bad);
        SkyBake::new(bad, "sky.hdr").err().expect("refused")
    };
    for (name, error) in [
        ("haze", refused(|o| o.haze = Some(-1.0))),
        ("haze", refused(|o| o.haze = Some(f64::NAN))),
        ("ground", refused(|o| o.ground.y = 1.5)),
        ("latitude", refused(|o| o.latitude = 91.0)),
        ("datetime", refused(|o| o.datetime = "noon".into())),
        ("stars 100001", refused(|o| o.stars = 100_001)),
        ("light_pollution", refused(|o| o.light_pollution = 1.1)),
        ("light_pollution", refused(|o| o.light_pollution = f64::NAN)),
        ("clouds", refused(|o| o.clouds = Some(1.1))),
        (
            "cloud_darkness",
            refused(|o| o.cloud_darkness = Some(f64::NAN)),
        ),
        (
            "cloud_type",
            refused(|o| o.cloud_type = Some(CloudType::Mix(Mix::default()))),
        ),
        ("gain", refused(|o| o.gain = Some(0.0))),
        ("gain", refused(|o| o.gain = Some(f64::NAN))),
        ("size 32x32", refused(|o| o.size = [32, 32])),
        ("size 0x0", refused(|o| o.size = [0, 0])),
    ] {
        assert!(error.contains(name), "{name}: {error}");
    }
    for (name, json) in [
        ("wind", serde_json::json!({ "wind": 0.3 })),
        ("sunny", serde_json::json!({ "weather": "sunny" })),
        ("cloud_type", serde_json::json!({ "cloud_type": "nimbus" })),
        (
            "cloud_type",
            serde_json::json!({ "cloud_type": { "nimbus": 1 } }),
        ),
        ("cloud_type", serde_json::json!({ "cloud_type": 3 })),
    ] {
        let error = serde_json::from_value::<Options>(json).unwrap_err();
        assert!(error.to_string().contains(name), "{error}");
    }
}

/// As a script's options are read.
#[test]
fn a_weather_and_a_cloud_type_are_named_in_any_case() {
    for (weather, name) in [("Storm", "Cumulus"), ("STORM", "cumulus")] {
        let json = serde_json::json!({ "weather": weather, "cloud_type": name });
        let options: Options = decode(json).unwrap();
        assert_eq!(options.weather, Weather::Storm);
        assert_eq!(options.cloud_type, Some(CloudType::One(Name::Cumulus)));
    }
}
