use super::maps_gpu_tests::{draw, set_casting, view, yard, LAMPS, RES};
use crate::warm::Warming;
use rusty_scene::parse_scene_text;

#[test]
fn gpu_a_load_makes_the_maps_a_hidden_light_will_cast_into() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let (old, ..) = yard();
    let mut view = view(&r);
    let before = draw(&mut r, &mut view, &old);
    let (mut next, _, flash) = yard();
    set_casting(&mut next, flash, true);
    next.world.set_active(flash, false);
    let sparse = r#"{"entities": [], "next_entity_id": 1, "selected_entity_id": null}"#;
    let mut data = parse_scene_text(sparse, "next.scene").unwrap();
    data.entities = next.world.collect_entities();
    data.lightmaps = (*next.lightmaps).clone();
    let mut warming = Warming::plan(&data);
    while !warming.is_done() {
        r.warm_step(&data, &mut warming);
    }
    assert_eq!(r.shadow_renderer.made(), LAMPS, "the baked sun's are not");
    let maps = r.shadow_renderer.views();
    assert!(
        draw(&mut r, &mut view, &old) == before,
        "the old scene's frame is as it was"
    );
    draw(&mut r, &mut view, &next);
    next.world.set_active(flash, true);
    draw(&mut r, &mut view, &next);
    assert!(
        r.shadow_renderer.views() == maps,
        "the flash's first frame makes none"
    );
}
