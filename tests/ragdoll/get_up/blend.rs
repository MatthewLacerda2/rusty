//! The blend: the first frame drawn after `GetUp` is the fallen pose, the frame
//! after the blend is the clip's, and two runs draw the same bones.

use glam::Vec3;
use rusty::components::TransformComponent;
use rusty::scene::Scene;

use super::{assert_close, drawn, get_up, lying, BLEND, FIRST_HIPS};

/// Each bone's local pose as the clip stands (from 0.25 s on): the bind pose,
/// the hips at the clip's horizontal offset.
pub fn standing(scene: &Scene, rig: u32) -> Vec<(u32, TransformComponent)> {
    let mesh = scene.world.mesh(rig).unwrap();
    let skin = mesh.skin.as_ref().unwrap();
    let mut out = Vec::new();
    for (slot, bone) in mesh.skeleton.bones.iter().enumerate() {
        let mut local = skin.local_bind[slot];
        if slot == 0 {
            local.translation = Vec3::new(FIRST_HIPS.x, local.translation.y, FIRST_HIPS.z);
        }
        let m = skin.root_offset(slot) * local.matrix();
        out.push((bone.unwrap(), TransformComponent::from_matrix(m)));
    }
    out
}

pub fn assert_standing(scene: &Scene, rig: u32) {
    for (bone, want) in standing(scene, rig) {
        let t = scene.world.transform(bone).unwrap().clone();
        assert!(
            t.approx_eq(&want, 1e-4),
            "bone {bone}: {t:?}, want {want:?}"
        );
    }
}

#[test]
fn the_first_frame_is_the_fallen_pose_and_the_frame_after_the_blend_the_clips() {
    let (mut gw, rig) = lying(Vec3::new(0.7, 0.0, -0.4), 0.6, true);
    let before = drawn(&gw.scene().borrow(), rig);
    assert!(get_up(&gw, rig).is_some());
    crate::play::run(&mut gw, 1);
    assert_close(&before, &drawn(&gw.scene().borrow(), rig), 1e-4, "no snap");
    crate::play::run(&mut gw, BLEND / 2);
    let halfway = drawn(&gw.scene().borrow(), rig);
    let moved = halfway
        .iter()
        .zip(&before)
        .any(|(a, b)| a.distance(*b) > 0.1);
    assert!(moved, "halfway, the body is rising");
    crate::play::run(&mut gw, BLEND / 2);
    let s = gw.scene().borrow();
    assert_standing(&s, rig);
    assert!(!s.ragdoll_enabled(rig), "handed back to the Animator");
}

#[test]
fn the_same_get_up_draws_the_same_bones_twice() {
    let bits = || {
        let (mut gw, rig) = lying(Vec3::new(-0.3, 0.0, 0.5), -1.1, false);
        get_up(&gw, rig);
        crate::play::run(&mut gw, BLEND / 2);
        let points = drawn(&gw.scene().borrow(), rig);
        points
            .iter()
            .flat_map(|p| p.to_array().map(f32::to_bits))
            .collect::<Vec<u32>>()
    };
    assert_eq!(bits(), bits());
}
