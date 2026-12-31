use super::*;
use rusty_components::{DetailLayer, RenderFace, RenderMode};

fn tint(r: f32) -> MaterialData {
    MaterialData::flat([r, 0.0, 0.0, 1.0])
}

#[test]
fn a_record_per_scene_name_and_variant_freed_with_its_name_or_scene() {
    let (a, b) = (SceneId::next(), SceneId::next());
    let mut m = MaterialRecords::default();
    let lit = m.slot((a, Some("red"), Variant::Lit), tint(0.1));
    assert_eq!(
        lit,
        m.slot((a, Some("red"), Variant::Lit), tint(0.2)),
        "kept"
    );
    assert_eq!(m.table.get(lit).color_tint[0], 0.2, "and rewritten");
    let unlit = m.slot((a, Some("red"), Variant::Unlit), tint(0.3));
    let other = m.slot((b, Some("red"), Variant::Lit), tint(0.4));
    let none = m.slot((a, None, Variant::Lit), tint(0.5));
    assert_eq!(
        [lit, unlit, other, none].map(|s| s != 0),
        [true; 4],
        "slot 0 is the flat record's"
    );
    let mut all = vec![lit, unlit, other, none];
    all.sort_unstable();
    all.dedup();
    assert_eq!(
        all.len(),
        4,
        "a scene, a variant and no material each a slot"
    );
    assert_eq!(
        m.variants_of(a, "red"),
        vec![(Variant::Lit, lit), (Variant::Unlit, unlit)]
    );
    m.release_name(a, "red");
    assert!(m.variants_of(a, "red").is_empty());
    assert_eq!(m.variants_of(b, "red"), vec![(Variant::Lit, other)]);
    m.release_scene(b);
    assert_eq!(m.kept(), vec![none]);
    assert_eq!(m.table.live(), 2, "the flat record and `none`");
}

#[test]
fn a_value_edit_rewrites_and_a_key_edit_rekeys() {
    let base = MaterialAsset::default();
    let with = |f: fn(&mut MaterialAsset)| {
        let mut m = base.clone();
        f(&mut m);
        m
    };
    let values: [fn(&mut MaterialAsset); 5] = [
        |m| m.base_color = [0.2, 0.3, 0.4],
        |m| m.metallic = 0.7,
        |m| m.emissive = [4.0; 3],
        |m| m.tiling = [2.0, 2.0],
        |m| drop(m.shader_params.insert("tint".into(), vec![1.0])),
    ];
    for f in values {
        assert!(!rekeys(&base, &with(f)), "{:?}", with(f));
    }
    let keys: [fn(&mut MaterialAsset); 5] = [
        |m| m.render_mode = RenderMode::Transparent,
        |m| m.sorting_priority = -1,
        |m| m.render_face = RenderFace::Both,
        |m| m.shader = Some("dissolve".into()),
        |m| m.base_color_map = Some("a.png".into()),
    ];
    for f in keys {
        assert!(rekeys(&base, &with(f)), "{:?}", with(f));
    }
    assert!(params_moved(&base, &with(values[4])));
    let cutout = with(|m| m.render_mode = RenderMode::Cutout);
    let mut cut = cutout.clone();
    cut.alpha_cutoff = 0.9;
    assert!(rekeys(&cutout, &cut), "a cutoff edit re-bakes");
    cut = cutout.clone();
    cut.base_color = [0.0; 3];
    assert!(!rekeys(&cutout, &cut), "a cutout's colour does not");
    let glass = with(|m| m.render_mode = RenderMode::Transparent);
    let mut faded = glass.clone();
    faded.alpha = 0.2;
    assert!(!rekeys(&glass, &faded));
    faded.blend_mode = rusty_components::BlendMode::Additive;
    assert!(rekeys(&glass, &faded));
}

#[test]
fn a_detail_value_edit_rewrites_and_its_map_rekeys() {
    let base = MaterialAsset::default();
    let layer = |map: Option<&str>, albedo_scale| MaterialAsset {
        detail: Some(DetailLayer {
            map: map.map(Into::into),
            albedo_scale,
            ..DetailLayer::default()
        }),
        ..MaterialAsset::default()
    };
    assert!(
        !rekeys(&base, &layer(None, 2.0)),
        "a mapless layer binds nothing"
    );
    assert!(
        rekeys(&base, &layer(Some("d.png"), 1.0)),
        "its map binds (#1997)"
    );
    let mapped = layer(Some("d.png"), 1.0);
    assert!(
        !rekeys(&mapped, &layer(Some("d.png"), 0.5)),
        "a scale is a value"
    );
    let masked = |mask: Option<&str>| MaterialAsset {
        detail: Some(DetailLayer {
            map: Some("d.png".into()),
            mask: mask.map(Into::into),
            ..DetailLayer::default()
        }),
        ..MaterialAsset::default()
    };
    assert!(
        rekeys(&masked(None), &masked(Some("m.png"))),
        "its mask binds (#2258)"
    );
    assert!(
        rekeys(&masked(Some("m.png")), &masked(Some("n.png"))),
        "a new mask binds"
    );
}

#[test]
fn a_normal_scale_edit_rewrites_the_record_without_a_rekey() {
    let base = MaterialAsset::default();
    let softer = MaterialAsset {
        normal_scale: 0.5,
        ..MaterialAsset::default()
    };
    assert!(!rekeys(&base, &softer), "it binds nothing");
}
