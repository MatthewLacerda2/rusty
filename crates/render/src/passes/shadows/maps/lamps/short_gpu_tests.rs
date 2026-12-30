use super::gpu_tests::{card, on_card, room, side_by_side, ROOMY};
use crate::gpu::memory::Reader;
use crate::passes::shadows::maps::gpu_tests::draw;
use rusty_core::settings::quality::LampAtlas;

#[test]
fn gpu_a_card_that_runs_short_gets_most_of_the_atlas_back_and_lamps_stay_shadowed() {
    let Some((mut r, mut view)) = on_card(ROOMY) else {
        return;
    };
    // With room for the new one beside the old, and with none, when the old one goes first.
    for (short, frames) in [((|_| card(24)) as Reader, 3), (|_| card(0), 1)] {
        let scene = room(2);
        r.pretend_card(ROOMY);
        draw(&mut r, &mut view, &scene);
        assert_eq!(side_by_side(&r), [2048, 2048]);
        r.pretend_card(short);
        for frame in 0..frames {
            draw(&mut r, &mut view, &scene);
            assert_eq!(side_by_side(&r), [1024, 1024]);
            let c = r.frame_counters;
            assert_eq!((c.shadowed_lights, c.shadow_lights_dropped), (2, 0));
            assert_eq!(c.shadow_atlas_rebaked > 0, frame == 0, "it settles");
        }
    }
}

/// With no memory for both atlases the old one goes before the new one is made, its bakes with it.
#[test]
fn gpu_tiles_outlive_a_shortage_that_leaves_room_to_copy_them() {
    let Some((mut r, mut view)) = on_card(ROOMY) else {
        return;
    };
    let scene = room(1);
    for (short, baked) in [((|_| card(100)) as Reader, 0), (|_| card(0), 6)] {
        r.quality.shadows.lamp_atlas_resolution = LampAtlas::Side(4096);
        r.pretend_card(ROOMY);
        r.shadow_renderer.atlas.fit.begin();
        let whole = draw(&mut r, &mut view, &scene);
        assert_eq!(side_by_side(&r), [4096, 4096]);
        r.pretend_card(short);
        assert!(draw(&mut r, &mut view, &scene) == whole);
        assert_eq!(side_by_side(&r), [2048, 2048]);
        assert_eq!(r.frame_counters.shadow_atlas_rebaked, baked);
    }
}
