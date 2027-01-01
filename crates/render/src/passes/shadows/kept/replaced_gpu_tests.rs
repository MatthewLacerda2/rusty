//! What writes or replaces the active layers behind the kept bakes: each owes a copy.

use glam::{Quat, Vec3};

use super::super::cache_tests::static_yard;
use super::copies_gpu_tests::{layers, settle, CASCADES};
use super::wood::{eye, Pair};
use crate::ibl::cubemap_capture::CaptureLens;

#[test]
fn gpu_the_frame_after_a_capture_or_a_resize_has_its_own_shadows() {
    let Some(mut pair) = Pair::new() else {
        return;
    };
    let mut scene = static_yard();
    let sun = scene.world.find_by_name("Sun").expect("the yard's sun");
    scene.world.transform_mut(sun).unwrap().rotation = Quat::from_rotation_x(-0.8);
    settle(&mut pair, &scene);
    let bare = pair.sun();
    pair.both(|r| {
        let lens = CaptureLens {
            shadows: true,
            ..Default::default()
        };
        let at = Vec3::new(0.0, 3.0, 0.0);
        r.capture_reflection_cubemap(&scene, at, 32, lens);
    });
    assert!(pair.sun() != bare, "control: a capture draws over them");
    let after = pair.frame("after a capture", &scene, &eye(2.0));
    let owed = (layers(after), after[0].shadow_draws);
    assert_eq!(owed, (CASCADES, 0), "copied from the kept bake");
    assert!(pair.sun() == bare);
    pair.both(|r| r.quality.shadows.sun_resolution = 512);
    let resized = pair.frame("resized", &scene, &eye(2.0));
    assert_eq!(layers(resized), CASCADES);
    let still = pair.frame("still again", &scene, &eye(2.0));
    assert_eq!(layers(still), 0);
}
