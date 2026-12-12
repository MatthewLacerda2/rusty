//! Bone lengths at their edges: back at 1 is bit-identical, characters are independent, runs agree.

use glam::Vec3;

use super::test_lengths::{bits, character, frames, pair, travel};
use rusty_asset::humanoid::rig_fixture::{rig, walk, Shape, LEFT_LOWER_ARM, LEFT_UPPER_ARM};
use rusty_scene::Scene;

#[test]
fn every_factor_back_at_one_poses_bit_identically() {
    let skin = rig(Shape::default());
    let clip = walk(&skin);
    let mut scene = Scene::new();
    let plain = character(&mut scene, &skin, &clip, &[]);
    let reset = character(
        &mut scene,
        &skin,
        &clip,
        &[("mixamorig:LeftArm", 1.5), ("mixamorig:Hips", 0.7)],
    );
    for bone in ["mixamorig:LeftArm", "mixamorig:Hips"] {
        scene
            .set_bone_length(reset, bone, 1.0)
            .expect("a bone of the rig");
    }
    let rest = |s: &Scene, o: u32| {
        let bones = s.world.mesh(o).expect("a mesh").skeleton.ids();
        let t = bones
            .iter()
            .map(|&b| s.world.transform(b).expect("a bone").clone());
        t.flat_map(|t| t.position.to_array())
            .map(f32::to_bits)
            .collect::<Vec<_>>()
    };
    assert_eq!(rest(&scene, plain), rest(&scene, reset), "the rest pose");
    let (a, b) = (
        frames(&mut scene, plain, &clip),
        frames(&mut scene, reset, &clip),
    );
    assert_eq!(bits(&a), bits(&b), "the clip pose");
    let (own, _) = travel(&skin, &[]);
    let (back, _) = travel(&skin, &[("mixamorig:LeftArm", 1.0)]);
    assert_eq!(
        own.position.to_array().map(f32::to_bits),
        back.position.to_array().map(f32::to_bits)
    );
}

#[test]
fn two_characters_of_one_model_keep_their_own_lengths() {
    let skin = rig(Shape::default());
    let clip = walk(&skin);
    let mut scene = Scene::new();
    let short = character(&mut scene, &skin, &clip, &[("mixamorig:LeftArm", 0.5)]);
    let plain = character(&mut scene, &skin, &clip, &[]);
    let long = character(&mut scene, &skin, &clip, &[("mixamorig:LeftArm", 2.0)]);
    let reach = |j: &[Vec3]| j[LEFT_LOWER_ARM].distance(j[LEFT_UPPER_ARM]);
    let (s, p, l) = (
        frames(&mut scene, short, &clip),
        frames(&mut scene, plain, &clip),
        frames(&mut scene, long, &clip),
    );
    let mut fresh = Scene::new();
    let lone = character(&mut fresh, &skin, &clip, &[]);
    assert_eq!(
        bits(&p),
        bits(&frames(&mut fresh, lone, &clip)),
        "the plain one is untouched"
    );
    assert!((reach(&s[3]) * 4.0 - reach(&l[3])).abs() < 1e-4);
}

#[test]
fn two_runs_pose_the_same() {
    let skin = rig(Shape::default());
    let clip = walk(&skin);
    let lengths = [("mixamorig:LeftArm", 1.3), ("mixamorig:LeftLeg", 0.9)];
    let (_, a) = pair(&skin, &clip, &lengths);
    let (_, b) = pair(&skin, &clip, &lengths);
    assert_eq!(bits(&a), bits(&b));
    let (x, _) = travel(&skin, &lengths);
    let (y, _) = travel(&skin, &lengths);
    assert_eq!(x, y);
}
