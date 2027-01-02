use crate::settings::quality::QualityPresets;

#[test]
fn a_mesh_lod_threshold_is_read_from_nought_up_and_one_by_default() {
    let presets = QualityPresets::default();
    for preset in &presets.presets {
        assert_eq!(preset.values.mesh_lod_threshold, 1.0, "{}", preset.name);
    }
    let set = |value: serde_json::Value| {
        presets.edited("High", &serde_json::json!({ "mesh_lod_threshold": value }))
    };
    assert_eq!(set(0.into()).unwrap().values.mesh_lod_threshold, 0.0);
    for wild in [
        serde_json::json!(-0.5),
        serde_json::json!(65),
        serde_json::Value::Null,
    ] {
        assert!(set(wild).is_err());
    }
    let refused = set(serde_json::json!(-0.5)).unwrap_err();
    assert!(refused.contains("mesh_lod_threshold -0.5"), "{refused}");
    let older = serde_json::json!({ "presets": [{ "name": "X" }] });
    let older: QualityPresets = serde_json::from_value(older).unwrap();
    assert_eq!(older.presets[0].values.mesh_lod_threshold, 1.0);
}
