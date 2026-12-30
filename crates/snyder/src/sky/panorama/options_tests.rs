use super::tests::options;
use super::*;

#[test]
fn a_bad_option_is_refused_by_name() {
    let refused = |change: fn(&mut Options)| {
        let mut bad = options("2026-06-21T12:00:00Z", 32);
        change(&mut bad);
        SkyBake::new(bad, "sky.hdr").err().expect("refused")
    };
    for (name, error) in [
        ("haze", refused(|o| o.haze = -1.0)),
        ("haze", refused(|o| o.haze = f64::NAN)),
        ("ground", refused(|o| o.ground.y = 1.5)),
        ("latitude", refused(|o| o.latitude = 91.0)),
        ("datetime", refused(|o| o.datetime = "noon".into())),
        ("stars 100001", refused(|o| o.stars = 100_001)),
        ("light_pollution", refused(|o| o.light_pollution = 1.1)),
        ("light_pollution", refused(|o| o.light_pollution = f64::NAN)),
        ("gain", refused(|o| o.gain = Some(0.0))),
        ("gain", refused(|o| o.gain = Some(f64::NAN))),
        ("size 32x32", refused(|o| o.size = [32, 32])),
        ("size 0x0", refused(|o| o.size = [0, 0])),
    ] {
        assert!(error.contains(name), "{name}: {error}");
    }
    let json = serde_json::json!({ "clouds": 0.3 });
    let error = serde_json::from_value::<Options>(json).unwrap_err();
    assert!(error.to_string().contains("clouds"), "{error}");
}
