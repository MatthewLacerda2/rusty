//! Two-bone IK reaches with the lengths a character's build gives its limbs.

use glam::Vec3;

use super::{bone_at, play, rig_with};

/// 0.85 m from the spine: past the arm's 0.39 + 0.35, within 0.39 + 1.5 × 0.35.
const FAR: Vec3 = Vec3::new(0.6, 1.8, 0.0);

fn reach(length: f32) -> String {
    format!(
        "return {{ Start = function(id)\n\
  Animator.SetBoneLength(id, 'arm', {length})\n\
  Animator.AddTwoBoneIK(id, 'Arm', 'spine', 'arm', 'finger')\n\
  Animator.SetIKTarget(id, 'Arm', {}, {}, {})\n\
  Animator.SetIKHint(id, 'Arm', 0.3, 3, 0)\nend }}",
        FAR.x, FAR.y, FAR.z
    )
}

#[test]
fn a_lengthened_arm_reaches_a_target_the_model_cannot() {
    let finger = |length: f32| {
        let (scene, rig) = rig_with(&reach(length), |_, _| {});
        let gw = play(scene, 5);
        let s = gw.scene().borrow();
        bone_at(&s, rig, "finger")
    };
    let (plain, long) = (finger(1.0), finger(1.5));
    assert!(
        plain.distance(FAR) > 0.05,
        "out of the model's reach: {plain:?}"
    );
    assert!(
        long.abs_diff_eq(FAR, 1e-4),
        "the long arm reaches it: {long:?}"
    );
}
