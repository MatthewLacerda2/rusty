//! A material's `extras`: the surface and part width it names, and what is left out.

use super::super::extras::parse;
use super::super::import::import;

fn surfaces(name: &str, materials: &str) -> Vec<(Option<String>, Option<f32>)> {
    let dir = rusty_test_support::temp::dir().join(format!("rusty_gltf_extras_{name}"));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("m.gltf");
    let json = format!(r#"{{"asset":{{"version":"2.0"}},"materials":[{materials}]}}"#);
    std::fs::write(&path, json).unwrap();
    let asset = import(&path).unwrap();
    asset
        .materials
        .into_iter()
        .map(|m| (m.surface, m.part_m))
        .collect()
}

#[test]
fn a_material_keeps_its_surface_and_part_width() {
    let got = surfaces(
        "kept",
        r#"{"name":"A","extras":{"surface":"brick"}},
           {"name":"B","extras":{"surface":"painted_metal","part_m":0.02,"finish":"old"}},
           {"name":"C"}, {"name":"D","extras":{"other":1}}, {"name":"E","extras":[1]}"#,
    );
    let named = |s: &str| Some(s.to_string());
    let want = [
        (named("brick"), None),
        (named("painted_metal"), Some(0.02)),
        (None, None),
        (None, None),
        (None, None),
    ];
    assert_eq!(got, want);
}

#[test]
fn a_bad_value_is_left_out_and_never_fails_the_import() {
    let got = surfaces(
        "bad",
        r#"{"extras":{"surface":3,"part_m":-1}}, {"extras":{"surface":"a/b","part_m":"1"}},
           {"extras":{"surface":"","part_m":0}}, {"extras":{"surface":"wood","part_m":1e39}},
           {"extras":{"part_m":1e400}}"#,
    );
    let wood = Some("wood".to_string());
    let none = (None, None);
    assert_eq!(
        got,
        [none.clone(), none.clone(), none.clone(), (wood, None), none]
    );
}

#[test]
fn each_value_left_out_is_named_once() {
    let (_, faults) = parse(r#"{"surface":"no such","part_m":null}"#);
    assert_eq!(faults.len(), 2, "{faults:?}");
    assert!(faults[0].contains("no such"), "{faults:?}");
    assert!(faults[1].contains("part_m"), "{faults:?}");
    let long = format!(r#"{{"surface":"{}"}}"#, "x".repeat(65));
    let (told, faults) = parse(&long);
    assert_eq!(told.surface, None);
    assert!(faults[0].len() < 100, "{faults:?}");
    assert!(parse(r#"{"surface":"brick"}"#).1.is_empty());
}
