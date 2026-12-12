//! A character with bone lengths gets up into its own lengths, not the model's.

use glam::Vec3;
use rusty::scene::skeleton::RagdollOptions;
use rusty::scene::Scene;

use super::{fallen, get_up, lay, BLEND};
use crate::ragdoll::rig;

#[test]
fn a_get_up_ends_in_the_lengthened_pose() {
    let mut scene = Scene::new();
    rig::floor(&mut scene);
    let rig = rig::character(&mut scene, Vec3::ZERO, false);
    lay(&mut scene, rig, Vec3::new(0.4, 0.0, 0.2), 0.3, true);
    let elbow = rig::bone(&scene, rig, "LeftForeArm");
    let rest = scene.world.transform(elbow).unwrap().position;
    scene
        .set_bone_length(rig, "mixamorig:LeftArm", 1.5)
        .unwrap();
    scene
        .build_ragdoll(rig, &RagdollOptions::default())
        .unwrap();
    let mut gw = fallen(scene, rig);
    assert!(get_up(&gw, rig).is_some());
    crate::play::run(&mut gw, BLEND + 2);
    let s = gw.scene().borrow();
    assert!(!s.ragdoll_enabled(rig), "handed back to the Animator");
    let local = s.world.transform(elbow).unwrap().position;
    assert!(
        local.abs_diff_eq(rest * 1.5, 1e-4),
        "{local:?} vs 1.5 × {rest:?}"
    );
}
