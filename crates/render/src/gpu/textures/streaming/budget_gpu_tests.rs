use super::gpu_tests::{boxes, draw, gradient, settle};

const RES: u32 = 256;

#[test]
fn gpu_a_budget_below_the_scenes_need_holds_texture_memory_under_it() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    r.stream_textures(true);
    let maps: Vec<_> = (0..4)
        .map(|i| gradient(&format!("budget_{i}"), 512))
        .collect();
    let placed: Vec<_> = maps.iter().map(|m| (m, 4.0)).collect();
    let scene = boxes(&placed);
    let all: Vec<_> = maps.iter().collect();
    r.quality.texture_streaming.budget_mb = 64;
    settle(&mut r, &scene, RES, &all);
    let need = r.frame_counters.texture_bytes;
    assert!(
        need > 1 << 20,
        "the scene needs {need} bytes: more than the budget below"
    );
    r.quality.texture_streaming.budget_mb = 1;
    settle(&mut r, &scene, RES, &all);
    let held = r.frame_counters.texture_bytes;
    assert!(held <= 1 << 20, "{held} bytes resident over a 1 MB budget");
    r.quality.texture_streaming.budget_mb = 64;
    settle(&mut r, &scene, RES, &all);
    let levels: Vec<_> = all
        .iter()
        .map(|m| super::gpu_tests::dropped(&r, m))
        .collect();
    assert_eq!(
        levels, [1; 4],
        "a raised budget brings back what the screen size needs"
    );
    assert!(r.frame_counters.texture_bytes > held);
}

#[test]
fn gpu_a_budget_too_small_wants_the_levels_the_screen_can_show() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    r.stream_textures(true);
    r.ask_video_memory(true);
    let maps: Vec<_> = (0..4)
        .map(|i| gradient(&format!("wanted_{i}"), 512))
        .collect();
    let placed: Vec<_> = maps.iter().map(|m| (m, 4.0)).collect();
    let (scene, all) = (boxes(&placed), maps.iter().collect::<Vec<_>>());
    let row = |r: &crate::Renderer| r.video_memory().expect("drawn").parts[0];
    r.quality.texture_streaming.budget_mb = 64;
    settle(&mut r, &scene, RES, &all);
    let roomy = row(&r);
    assert_eq!((roomy.name, roomy.limit), ("textures", Some(64 << 20)));
    assert_eq!(roomy.wanted, Some(roomy.held));
    r.quality.texture_streaming.budget_mb = 1;
    settle(&mut r, &scene, RES, &all);
    let short = row(&r);
    let wanted = short.wanted.expect("asked");
    assert!(short.held <= 1 << 20 && wanted > 1 << 20, "{short:?}");
    // Each box spans under half the texture: the top level shows nothing the next does not.
    let top = 4 * 512 * 512 * 4;
    assert_eq!(wanted, roomy.held - top);
    r.quality.texture_streaming.budget_mb = 64;
    settle(&mut r, &scene, RES, &all);
    assert_eq!(
        row(&r).held,
        wanted,
        "and a raised budget brings back just those"
    );
    r.stream_textures(false);
    draw(&mut r, &scene, RES);
    let free = row(&r);
    assert_eq!((free.limit, free.wanted), (None, Some(roomy.held)));
}

#[test]
fn gpu_a_group_index_taken_by_another_map_is_that_maps_sight() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    r.stream_textures(true);
    let (was, now) = (gradient("group_was", 64), gradient("group_now", 64));
    let mut scene = boxes(&[(&was, 2.0)]);
    draw(&mut r, &scene, RES);
    draw(&mut r, &scene, RES);
    r.invalidate_textures(&[was.as_str().to_owned()]);
    scene.materials.get_mut("m0").unwrap().base_color_map = Some(now.clone());
    draw(&mut r, &scene, RES);
    let sight = |map: &rusty_asset::MapRef| r.streaming.sights.of(map.as_str());
    assert!(sight(&now).is_some_and(|(_, drawn)| drawn), "drawn now");
    assert!(sight(&was).is_some_and(|(_, drawn)| !drawn), "and no more");
}
