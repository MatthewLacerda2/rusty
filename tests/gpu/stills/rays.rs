//! The surface cache's still scene: the lab seen from its doorway room, whose camera runs
//! the cache, held on the rays it traces beside the usual counts.

use rusty::core::settings::quality::EffectQuality;
use rusty::dev::harness::Harness;

use super::budgets;
use super::scene::{hold, still_after};

/// Frames until the cache's patches, whose light stands for 256 at most, rest.
const AT_REST: u32 = 480;

/// The lab's cameras are all active in the saved scene: leave the doorway's alone, as the
/// room's scenario does.
fn doorway(harness: &Harness) {
    let world = harness.world.borrow();
    let mut scene = world.scene().borrow_mut();
    let views = scene.find_entity_by_name("Viewpoints").expect("the views");
    for camera in scene.world.children(views) {
        let name = scene.world.name(camera).map(|n| n.clone());
        let doorway = name.as_deref() == Some("DoorwayView");
        scene.world.set_active(camera, doorway);
    }
}

fn raise_quality(harness: &Harness) {
    let world = harness.world.borrow();
    let mut scene = world.scene().borrow_mut();
    let camera = scene
        .find_entity_by_name("DoorwayView")
        .expect("the camera");
    let mut post = scene.world.post_processing_mut(camera).expect("its volume");
    post.surface_cache.quality = EffectQuality::High;
}

#[test]
fn gpu_a_still_surface_cache_scene_keeps_to_its_budget() {
    rusty_test_support::alone!(|| {
        let out = crate::temp::dir().join("still_doorway");
        let Some((mut harness, _)) = still_after("lab", &out, doorway) else {
            return;
        };
        assert!(harness.settle((320, 180), AT_REST), "the cache settles");
        hold("lab doorway", &mut harness, &budgets::DOORWAY).unwrap_or_else(|w| panic!("{w}"));

        // Planted work: the same patches asked for more rays.
        raise_quality(&harness);
        assert!(harness.settle((320, 180), 2), "the frame renders");
        let failed = hold("lab doorway", &mut harness, &budgets::DOORWAY);
        let said = failed.expect_err("more rays pass the budget");
        let count = "`lab doorway`: surface_cache_rays is";
        assert!(
            said.contains(count) && said.contains("over its budget"),
            "{said}"
        );
        assert!(said.contains("surface_cache/run.rs"), "{said}");
    });
}
