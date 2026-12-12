//! Knocked down again while rising: `Enable` mid get-up starts the bodies from
//! the pose drawn, and the body falls again.

use glam::Vec3;

use super::{assert_close, drawn, get_up, lying, rig, BLEND};

#[test]
fn enable_mid_get_up_starts_the_bodies_from_the_drawn_pose() {
    let (mut gw, rig) = lying(Vec3::ZERO, 0.4, true);
    get_up(&gw, rig);
    crate::play::run(&mut gw, BLEND / 2);
    let before = drawn(&gw.scene().borrow(), rig);
    gw.scene()
        .borrow_mut()
        .set_ragdoll(rig, true, |_| None)
        .unwrap();
    crate::play::run(&mut gw, 1);
    assert_close(
        &before,
        &drawn(&gw.scene().borrow(), rig),
        0.05,
        "from the drawn pose",
    );
    crate::play::run(&mut gw, 90);
    let s = gw.scene().borrow();
    assert!(s.ragdoll_enabled(rig));
    let hips = s.world.world_position(rig::bone(&s, rig, "Hips"));
    assert!(hips.y < 0.4, "it fell again: hips at {hips}");
}
