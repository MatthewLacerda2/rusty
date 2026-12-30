use super::*;

#[test]
fn a_style_key_is_told_from_every_other_name() {
    for key in [
        "lived_in.brick.broad.3",
        "lived_in.brick.small.0",
        "city.glass.missing.0",
        "city.brick.broad.m0012abef",
        "city.stone.broad.1.plain",
        "city.stone.broad.1.plain (1)",
        "city.sidewalk.broad.1.13333",
        "city.sidewalk.broad.1.13333.u6667",
        "city.sidewalk.broad.1.13333.u6667.v12",
        "lived_in.brick.broad.3 (2)",
    ] {
        assert!(is_style_key(key), "{key}");
    }
    for key in [
        "brick",
        "entity_4_material",
        "kit/house.glb::a.brick.broad.1",
        "a.brick.wide.1",
        "a.brick.broad",
        "a.brick.broad.x",
        "a.brick.broad.m12",
        "a.brick.broad.1.u5",
        "a.brick.broad.1.plain.u5",
        "a.brick.broad.1.133.plain",
        "a.brick.broad.1.133.w5",
        "a.brick.broad.1.133.u1.v2.u3",
        "a.brick.broad.1 (x)",
        "a..broad.1",
    ] {
        assert!(!is_style_key(key), "{key}");
    }
}

#[test]
fn joints_that_start_elsewhere_wear_the_same_maps() {
    let maps = format!(
        "{}.13333",
        maps_key("s", "sidewalk", Class::Broad, Variant::Listed(1))
    );
    assert_eq!(shifted(&maps, [0, 0]), maps);
    let key = shifted(&maps, [6667, 12]);
    assert_eq!(key, "s.sidewalk.broad.1.13333.u6667.v12");
    assert_eq!(maps_of(&key), maps);
    for own in ["crate.u1", "s.brick.broad.1", "house.glb::a"] {
        assert_eq!(maps_of(own), own);
    }
}

#[test]
fn a_models_variant_is_the_same_on_every_machine_and_spreads() {
    assert_eq!(pick("assets/models/a.glb", "brick", 0), 0xd2df_e45a);
    let of = |i: u32| pick(&format!("assets/models/house_{i}.glb"), "brick", 0) % 4;
    let mut count = [0; 4];
    (0..400).for_each(|i| count[of(i) as usize] += 1);
    assert!(count.iter().all(|&n| n > 60), "{count:?}");
    assert_ne!(pick("a", "brick", 0), pick("a", "brick", 1));
    assert_ne!(pick("a", "brick", 0), pick("a", "stone", 0));
}
