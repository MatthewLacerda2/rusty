//! `Ragdoll.Build` after a bone-length change builds on the lengthened bones.

use glam::Vec3;
use rusty::components::AnimatorComponent;
use rusty::scene::skeleton::RagdollOptions;
use rusty::scene::Scene;

use super::rig;

#[test]
fn build_after_a_length_change_joins_each_bone_where_the_length_put_it() {
    let mut scene = Scene::new();
    let rig = rig::character(&mut scene, Vec3::ZERO, false);
    scene
        .world
        .set_animator(rig, Some(AnimatorComponent::default()));
    let bone = |s: &Scene, n: &str| rig::bone(s, rig, n);
    let rest = scene
        .world
        .transform(bone(&scene, "LeftForeArm"))
        .unwrap()
        .position;
    scene
        .set_bone_length(rig, "mixamorig:LeftArm", 1.5)
        .unwrap();
    scene
        .build_ragdoll(rig, &RagdollOptions::default())
        .unwrap();
    let elbow = bone(&scene, "LeftForeArm");
    let local = scene.world.transform(elbow).unwrap().position;
    assert!(
        local.abs_diff_eq(rest * 1.5, 1e-6),
        "{local:?} vs 1.5 × {rest:?}"
    );
    let joint = scene.world.joint(elbow).unwrap().clone();
    assert_eq!(joint.connected_body, Some(bone(&scene, "LeftArm")));
    let at = scene.world.world_position(elbow);
    let anchored = scene.world.transform_point(elbow, joint.anchor);
    assert!(
        anchored.abs_diff_eq(at, 1e-5),
        "the joint sits at the lengthened elbow: {anchored:?} vs {at:?}"
    );
    if !joint.auto_configure_connected_anchor {
        let other = scene
            .world
            .transform_point(bone(&scene, "LeftArm"), joint.connected_anchor);
        assert!(
            other.abs_diff_eq(at, 1e-5),
            "both ends agree: {other:?} vs {at:?}"
        );
    }
}
