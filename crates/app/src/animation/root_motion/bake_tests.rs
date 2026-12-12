//! *Bake Into Pose*: a part of the root bone's motion kept in the pose is neither stripped from it
//! nor measured as root motion, the rotation and the XZ travel independently.

use std::f32::consts::FRAC_PI_2;

use glam::{Mat4, Quat, Vec3};

use super::super::sample_pose;
use super::super::test_rig::*;
use super::tests::{run, total};
use super::RootBone;
use rusty_asset::anim_data::{Interpolation, Track};
use rusty_asset::mesh_data::JointTransform;
use rusty_components::{AnimatorComponent, MeshComponent, Motion};

/// The hips travel 1 m along +X and yaw a quarter turn over one second.
fn arc() -> MeshComponent {
    let mut clip = slide("Arc", &[HIPS], 0.0, 1.0, 1.0);
    clip.tracks[HIPS].rotation = Track {
        times: vec![0.0, 1.0],
        values: vec![Quat::IDENTITY, Quat::from_rotation_y(FRAC_PI_2)],
        interpolation: Interpolation::Linear,
    };
    mesh(vec![clip])
}

fn rooted(rotation: bool, position_xz: bool) -> AnimatorComponent {
    let mut anim = animator(Motion::Clip("Arc"), None, 0.0);
    anim.apply_root_motion = true;
    anim.bake_rotation_into_pose = rotation;
    anim.bake_position_xz_into_pose = position_xz;
    anim
}

/// The hips as the Animator writes them, halfway through the clip.
fn posed_hips(anim: &AnimatorComponent, mesh: &MeshComponent) -> JointTransform {
    let mut anim = anim.clone();
    anim.base.time = 0.5;
    let (skin, mut pose) = sample_pose(&anim, mesh, None).expect("a skinned rig");
    RootBone::of(skin, &anim)
        .expect("hips")
        .strip(skin, &mut pose);
    pose[HIPS].expect("keyed")
}

fn yaw(q: Quat) -> f32 {
    super::yaw_of(q)
}

fn close(a: Vec3, b: Vec3) -> bool {
    a.distance(b) < 1e-3
}

#[test]
fn baking_the_rotation_keeps_the_turn_in_the_pose_and_still_takes_the_travel() {
    let mesh = arc();
    let anim = rooted(true, false);
    let hips = posed_hips(&anim, &mesh);
    assert!(
        (yaw(hips.rotation) - FRAC_PI_2 / 2.0).abs() < 1e-3,
        "{hips:?}"
    );
    assert!(
        close(hips.translation, Vec3::ZERO),
        "travel stripped: {hips:?}"
    );
    let done = total(&run(&mut anim.clone(), &mesh, 60));
    assert_eq!(done.yaw, 0.0, "the mover never turns");
    // Unturned, the mover follows the clip's own straight path.
    assert!(close(done.position, Vec3::X), "{done:?}");
}

#[test]
fn by_default_both_the_turn_and_the_travel_leave_the_pose() {
    let mesh = arc();
    let anim = rooted(false, false);
    let hips = posed_hips(&anim, &mesh);
    assert!(yaw(hips.rotation).abs() < 1e-3, "{hips:?}");
    assert!(close(hips.translation, Vec3::ZERO), "{hips:?}");
    let done = total(&run(&mut anim.clone(), &mesh, 60));
    assert!((done.yaw - FRAC_PI_2).abs() < 1e-3, "{done:?}");
}

#[test]
fn baking_the_position_keeps_the_travel_in_the_pose_and_still_takes_the_turn() {
    let mesh = arc();
    let anim = rooted(false, true);
    let hips = posed_hips(&anim, &mesh);
    assert!(yaw(hips.rotation).abs() < 1e-3, "turn stripped: {hips:?}");
    // Read in the frame the entity turns (45° by now), the hips keep their authored world path.
    let turned = Quat::from_rotation_y(FRAC_PI_2 / 2.0);
    assert!(close(turned * hips.translation, Vec3::X * 0.5), "{hips:?}");
    let done = total(&run(&mut anim.clone(), &mesh, 60));
    assert!((done.yaw - FRAC_PI_2).abs() < 1e-3, "{done:?}");
    assert!(close(done.position, Vec3::ZERO), "{done:?}");
}

#[test]
fn baking_both_leaves_the_pose_as_authored_and_moves_nothing() {
    let mesh = arc();
    let anim = rooted(true, true);
    let hips = posed_hips(&anim, &mesh);
    assert!(
        (yaw(hips.rotation) - FRAC_PI_2 / 2.0).abs() < 1e-3,
        "{hips:?}"
    );
    assert!(close(hips.translation, Vec3::X * 0.5), "{hips:?}");
    assert!(total(&run(&mut anim.clone(), &mesh, 60)).is_zero());
}

fn off_centre_turn() -> MeshComponent {
    let bind = Vec3::new(0.0, 1.0, 0.5);
    let mut mesh = mesh(vec![turn("Arc", HIPS, 0.0)]);
    let skin = mesh.skin.as_mut().expect("skinned");
    skin.local_bind[HIPS].translation = bind;
    skin.bind_global[HIPS] = Mat4::from_translation(bind);
    let tracks = &mut mesh.clips[0].tracks[HIPS];
    tracks.translation = Track {
        times: vec![0.0, 1.0],
        values: vec![bind, bind],
        interpolation: Interpolation::Linear,
    };
    tracks.rotation.values = vec![Quat::IDENTITY, Quat::from_rotation_y(FRAC_PI_2)];
    mesh
}

#[test]
fn a_baked_travel_keeps_off_centre_hips_on_their_authored_spot_as_the_entity_turns() {
    let mesh = off_centre_turn();
    let hips = posed_hips(&rooted(false, true), &mesh);
    // The entity turned 45° about its origin; the hips stay put.
    let turned = Quat::from_rotation_y(FRAC_PI_2 / 2.0);
    let world = turned * hips.translation;
    assert!(close(world, Vec3::new(0.0, 1.0, 0.5)), "{world:?}");
}
