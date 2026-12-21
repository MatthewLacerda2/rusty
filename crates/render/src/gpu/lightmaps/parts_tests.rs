use super::super::Lightmaps;
use crate::readback::read_mip_bytes;
use crate::test_gpu::headless_or_skip;

fn page(name: &str, edge: u32, shade: u8) -> Vec<String> {
    let dir = rusty_test_support::temp::dir().join("rusty_parts");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    let texel = |x: u32, y: u32| image::Rgba([shade, (x * 40) as u8, (y * 40) as u8, 255]);
    image::RgbaImage::from_fn(edge, edge, texel)
        .save(&path)
        .unwrap();
    vec![path.to_string_lossy().into_owned()]
}

/// Half floats, eight bytes a texel: the preview pages' format.
fn corner(r: &crate::Renderer, maps: &Lightmaps, layer: u32, edge: u32) -> Vec<u8> {
    let texture = &maps.current.as_ref().unwrap().texture;
    read_mip_bytes(&r.device, &r.queue, (texture, 0, layer), (edge, edge), 8)
}

#[test]
fn gpu_two_scenes_bind_as_one_array_each_at_its_pages() {
    let Some(r) = headless_or_skip(4, 4) else {
        return;
    };
    let (device, writes) = (&r.device, (&r.queue, &r.staging));
    let (a, b) = (page("a.png", 4, 200), page("b.png", 2, 90));
    let mut maps = Lightmaps::new(device, true);
    maps.bind(device, writes, &b, &[], &[]);
    let b_alone = corner(&r, &maps, 0, 2);
    maps.bind(device, writes, &a, &[], &[]);
    let a_alone = corner(&r, &maps, 0, 4);

    assert!(maps.bind_parts(device, writes, &[[&a, &[], &[]], [&b, &[], &[]]]));
    assert_eq!(maps.bound_edge(), Some(4), "the larger page's edge");
    assert_eq!(
        corner(&r, &maps, 0, 4),
        a_alone,
        "a's page at its own layer"
    );
    assert_eq!(
        corner(&r, &maps, 1, 2),
        b_alone,
        "b's in its layer's corner"
    );
    let (pa, pb) = (maps.page(0).unwrap(), maps.page(1).unwrap());
    assert_eq!(
        (pa.scale, pb.scale),
        (1.0, 0.5),
        "b's UVs reach half the layer"
    );
    assert!(maps.page(2).is_none(), "no third page");
}

#[test]
fn gpu_a_join_keeps_the_bound_scene_and_an_unload_frees_the_gone_one() {
    let Some(r) = headless_or_skip(4, 4) else {
        return;
    };
    let (device, writes) = (&r.device, (&r.queue, &r.staging));
    let (a, b) = (page("ka.png", 4, 10), page("kb.png", 4, 20));
    let c = page("kc.png", 4, 30);
    let mut maps = Lightmaps::new(device, true);
    maps.bind(device, writes, &a, &[], &[]);
    let a_alone = corner(&r, &maps, 0, 4);
    let none: &[String] = &[];
    maps.bind_parts(device, writes, &[[&a, none, none], [&b, none, none]]);
    let two = maps.gpu_bytes();
    assert!(
        maps.cached_lists().is_empty(),
        "copied in, not cached twice"
    );
    let three = [[&a[..], none, none], [&b, none, none], [&c, none, none]];
    maps.bind_parts(device, writes, &three);
    assert_eq!(
        corner(&r, &maps, 0, 4),
        a_alone,
        "a copied from the bound array"
    );
    let held = maps.gpu_bytes();
    assert!(held > two);
    maps.bind_parts(device, writes, &[[&a, none, none], [&c, none, none]]);
    assert!(maps.gpu_bytes() < held, "b's layer gone");
    let (before, layout) = (maps.gpu_bytes(), maps.layout());
    maps.bind_parts(device, writes, &[[&a, none, none]]);
    assert!(
        maps.gpu_bytes() < before && maps.layout() != layout,
        "one scene again"
    );
}

#[test]
fn gpu_a_scene_with_no_shadowmask_reads_lit_beside_one_with() {
    let Some(r) = headless_or_skip(4, 4) else {
        return;
    };
    let (device, writes) = (&r.device, (&r.queue, &r.staging));
    let (a, b) = (page("ma.png", 2, 50), page("mb.png", 2, 60));
    let mask = page("ma_mask.png", 2, 0);
    let mut maps = Lightmaps::new(device, true);
    let none: &[String] = &[];
    maps.bind_parts(device, writes, &[[&a, none, &mask], [&b, none, none]]);
    assert!(maps.masked());
    let texture = &maps.masks.as_ref().unwrap().texture;
    let lit = read_mip_bytes(&r.device, &r.queue, (texture, 0, 1), (2, 2), 4);
    assert!(lit.iter().all(|&v| v == u8::MAX), "b's mask layer: {lit:?}");
}

#[test]
fn gpu_an_additive_scene_s_object_reads_its_own_page_of_the_one_array() {
    use rusty_scene::lighting::lightmap_set::{LightmapEntry, LightmapSet};
    let Some(r) = headless_or_skip(4, 4) else {
        return;
    };
    let (device, writes) = (&r.device, (&r.queue, &r.staging));
    let mut scene = rusty_scene::Scene::new();
    let (wall, floor) = (
        scene.add_entity("Wall".into()),
        scene.add_entity("Floor".into()),
    );
    let entry = |entity| LightmapEntry {
        entity,
        page: 0,
        scale_offset: [0.5, 0.5, 0.5, 0.0],
    };
    scene.lightmaps.pages = page("sa.png", 4, 1);
    scene.lightmaps.insert(entry(wall));
    let mut b = LightmapSet::default();
    b.pages = page("sb.png", 2, 2);
    b.insert(entry(floor));
    scene.join_lightmaps(1, b);
    let mut maps = Lightmaps::new(device, true);
    maps.bind_parts(device, writes, &scene.lightmaps.part_lists());
    let object = |id| {
        let at = (glam::Mat4::IDENTITY, glam::Vec3::ZERO);
        crate::draw::uniforms::solid_object(&scene, id, at, &Default::default(), &maps, true)
    };
    assert_eq!(object(wall).lightmap_page, 1);
    assert_eq!(object(wall).lightmap_st, [0.5, 0.5, 0.5, 0.0]);
    assert_eq!(object(floor).lightmap_page, 2, "b's page follows a's");
    assert_eq!(
        object(floor).lightmap_st,
        [0.25, 0.25, 0.25, 0.0],
        "in its corner"
    );
}
