//! The transparent-surface field table: every row reads back what it wrote, and
//! each kind refuses or clamps what it cannot hold.

use super::super::field::*;
use super::super::MaterialLibrary;
use rusty_components::{BlendMode, MaterialAsset};

fn one() -> MaterialLibrary {
    MaterialLibrary::from([("k".to_string(), MaterialAsset::default())])
}

fn field(name: &str) -> &'static SurfaceField {
    surface_field(name).expect("a surface field")
}

#[test]
fn every_row_reads_back_what_it_wrote() {
    for f in material_fields() {
        let mut materials = one();
        // Room for either step count to take its range's end without crossing the other.
        let m = materials.get_mut("k").unwrap();
        (m.height_min_steps, m.height_max_steps) = (1, 64);
        let value = match f.kind {
            SurfaceKind::Choice(names) => SurfaceValue::Text(names().last().unwrap().to_string()),
            SurfaceKind::Toggle => SurfaceValue::Bool(!matches!(
                (f.get)(&materials["k"]),
                SurfaceValue::Bool(true)
            )),
            SurfaceKind::Number(ref r) => SurfaceValue::Number(*r.end()),
            SurfaceKind::Color(_) => SurfaceValue::Color([0.25, 0.5, 0.75]),
            SurfaceKind::Vec2(ref r) => SurfaceValue::Vec2([*r.start(), 2.5]),
        };
        set_surface(&mut materials, "k", f, value.clone()).unwrap();
        assert_eq!((f.get)(&materials["k"]), value, "{}", f.key);
    }
}

#[test]
fn rows_are_found_by_key_or_api_name_and_unique() {
    assert_eq!(field("blend_mode").api, "BlendMode");
    assert_eq!(field("receiveshadows").key, "receive_shadows");
    let all: Vec<_> = material_fields().collect();
    for (i, f) in all.iter().enumerate() {
        let same = all[..i].iter().any(|g| g.key == f.key || g.api == f.api);
        assert!(!same, "{} is listed twice", f.key);
    }
}

#[test]
fn a_choice_parses_in_any_case_and_refuses_an_unknown_name() {
    let mut materials = one();
    let blend = field("blend_mode");
    set_surface(
        &mut materials,
        "k",
        blend,
        SurfaceValue::Text("additive".into()),
    )
    .unwrap();
    assert_eq!(materials["k"].blend_mode, BlendMode::Additive);
    let err = set_surface(
        &mut materials,
        "k",
        blend,
        SurfaceValue::Text("glow".into()),
    );
    assert!(err.unwrap_err().contains("Multiply"), "names the choices");
    assert_eq!(materials["k"].blend_mode, BlendMode::Additive, "unchanged");
}

#[test]
fn a_value_of_the_wrong_kind_is_refused() {
    let mut materials = one();
    let shadows = field("receive_shadows");
    let err = set_surface(&mut materials, "k", shadows, SurfaceValue::Number(0.0));
    assert!(err.unwrap_err().contains("boolean"));
    assert!(materials["k"].receive_shadows);
}

#[test]
fn the_defaults_preserve_specular_and_receive_shadows() {
    let m = MaterialAsset::default();
    assert_eq!(m.blend_mode, BlendMode::Alpha);
    assert!(m.preserve_specular && m.receive_shadows);
    assert!(BlendMode::Alpha.preserves_specular());
    assert!(!BlendMode::Multiply.preserves_specular());
    assert!(!BlendMode::Premultiply.preserves_specular());
}

#[test]
fn a_pair_is_clamped_per_component() {
    let mut materials = one();
    let tiling = SurfaceValue::Vec2([5000.0, -3.0]);
    set_surface(&mut materials, "k", field("Tiling"), tiling).unwrap();
    assert_eq!(materials["k"].tiling, [1000.0, -3.0]);
    let err = set_surface(
        &mut materials,
        "k",
        field("offset"),
        SurfaceValue::Number(1.0),
    );
    assert!(err.unwrap_err().contains("{x, y}"));
}

#[test]
fn tiling_and_offset_hints_follow_the_mapping() {
    use rusty_components::UvMapping;
    let hint = |name, mapping| {
        let m = MaterialAsset {
            uv_mapping: mapping,
            ..MaterialAsset::default()
        };
        (field(name).hint)(&m)
    };
    for name in ["tiling", "offset"] {
        let uv0 = hint(name, UvMapping::Uv0).expect("a UV0 hint");
        assert!(uv0.starts_with("Unity's"), "{name}: {uv0}");
        for world in [UvMapping::Planar, UvMapping::Triplanar] {
            let w = hint(name, world).expect("a world-mapping hint");
            assert!(w.contains("World Size"), "{name}: {w}");
        }
    }
    assert!(hint("offset", UvMapping::Uv0)
        .unwrap()
        .contains("down the surface"));
    assert_eq!(hint("blend_mode", UvMapping::Uv0), None);
}

#[test]
fn the_normal_scale_is_held_to_hdrps_range_and_saves_with_the_material() {
    let mut materials = MaterialLibrary::from([("k".to_string(), MaterialAsset::default())]);
    let row = field("NormalScale");
    assert!(!(row.shown)(&materials["k"]), "no map, no slider");
    for (given, held) in [
        (9.0, 8.0),
        (-1.0, 0.0),
        (f32::NAN, 0.0),
        (f32::INFINITY, 8.0),
        (0.5, 0.5),
    ] {
        set_surface(&mut materials, "k", row, SurfaceValue::Number(given)).unwrap();
        assert_eq!(materials["k"].normal_scale, held, "given {given}");
    }
    let saved = serde_json::to_string(&materials["k"]).unwrap();
    let loaded: MaterialAsset = serde_json::from_str(&saved).unwrap();
    assert_eq!(loaded.normal_scale, 0.5);
    let unsaid: MaterialAsset = serde_json::from_str("{}").unwrap();
    assert_eq!(unsaid.normal_scale, 1.0);
}
