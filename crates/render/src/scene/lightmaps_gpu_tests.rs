//! A change of the lightmap set re-derives the objects whose entry changed, not the World.

use super::fixture::{frame, fresh, held, yard, RES};
use rusty_scene::lighting::lightmap_set::{LightmapEntry, LightmapSet};

fn entry(entity: u32, page: u32) -> LightmapEntry {
    LightmapEntry {
        entity,
        page,
        scale_offset: [1.0, 1.0, 0.0, 0.0],
    }
}

#[test]
fn gpu_a_scene_that_joins_or_leaves_with_no_bake_re_derives_no_other_object() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let mut scene = yard(6);
    frame(&mut r, &scene);
    let set = scene.settings();
    let piece = scene.join_loaded(None, "piece.scene".into(), set, &[], Default::default());
    scene.join_lightmaps(piece, LightmapSet::default());
    assert_eq!(frame(&mut r, &scene).1.render_extracted, 0, "the join");
    scene.unload_scene(piece).unwrap();
    assert_eq!(frame(&mut r, &scene).1.render_extracted, 0, "the leave");
    assert_eq!(held(&r, &scene), fresh(&mut r, &scene));
}

#[test]
fn gpu_an_entry_re_derives_its_object_and_the_first_bake_every_one() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let mut scene = yard(6);
    let ids = scene.world.ids_with_mesh();
    let mut extracted = |scene: &rusty_scene::Scene| {
        let made = frame(&mut r, scene).1.render_extracted;
        assert_eq!(held(&r, scene), fresh(&mut r, scene));
        made
    };
    extracted(&scene);
    scene.lightmaps.insert(entry(ids[0], 0));
    assert_eq!(
        extracted(&scene),
        6,
        "each reads whether the scene is baked"
    );
    scene.lightmaps.insert(entry(ids[1], 0));
    assert_eq!(extracted(&scene), 1, "a new entry");
    scene.lightmaps.insert(entry(ids[1], 1));
    assert_eq!(extracted(&scene), 1, "a moved one");
    scene.lightmaps.remove(ids[1]);
    assert_eq!(extracted(&scene), 1, "one gone");
    scene.lightmaps.channels.insert(ids[2], 0);
    assert_eq!(
        extracted(&scene),
        6,
        "each reads the probes' shadowmask now"
    );
}
