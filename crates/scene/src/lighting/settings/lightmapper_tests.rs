use super::{BakeSettings, Lightmapper};

#[test]
fn a_lightmapper_is_named_in_any_case_and_an_unknown_name_is_none() {
    for l in Lightmapper::ALL {
        assert_eq!(Lightmapper::from_name(&l.name().to_lowercase()), Some(l));
    }
    assert_eq!(Lightmapper::from_name("Enlighten"), None);
}

#[test]
fn a_file_without_a_lightmapper_takes_auto_and_a_set_one_survives_the_clamp() {
    let old: BakeSettings = serde_json::from_str(r#"{"samples":7}"#).unwrap();
    assert_eq!(old.lightmapper, Lightmapper::Auto);
    let set = BakeSettings {
        lightmapper: Lightmapper::Gpu,
        ..old
    };
    let text = serde_json::to_string(&set.sanitized()).unwrap();
    let back: BakeSettings = serde_json::from_str(&text).unwrap();
    assert_eq!(back.lightmapper, Lightmapper::Gpu);
}
