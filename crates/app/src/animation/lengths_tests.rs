//! Bone lengths on the humanoid rig fixture: the pose, the hips and the stride follow.

use glam::{Quat, Vec3};

use super::test_lengths::{character, joints_at_keeping_time, pair, travel, LEGS, RIGHT_FOOT};
use rusty_asset::humanoid::rig_fixture::{rig, walk, Shape, HIPS, LEFT_FOOT};
use rusty_asset::humanoid::rig_fixture::{LEFT_LOWER_ARM, LEFT_UPPER_ARM};
use rusty_asset::humanoid::{retarget, BoneMap, HumanoidSettings};
use rusty_asset::mesh_data::SkinData;
use rusty_asset::AnimationClip;
use rusty_scene::Scene;

fn assert_arm_is_longer(skin: &SkinData, clip: &AnimationClip) {
    let (plain, long) = pair(skin, clip, &[("mixamorig:LeftArm", 1.5)]);
    for (k, (p, l)) in plain.iter().zip(&long).enumerate() {
        let reach = |j: &[Vec3]| j[LEFT_LOWER_ARM].distance(j[LEFT_UPPER_ARM]);
        let (p, l) = (reach(p), reach(l));
        assert!(p > 0.1, "frame {k}: the arm has a length: {p}");
        assert!((l - 1.5 * p).abs() < 1e-4, "frame {k}: {l} vs 1.5 × {p}");
    }
}

#[test]
fn a_longer_arm_reaches_farther_on_an_own_clip_that_keys_translations() {
    let skin = rig(Shape::default());
    let clip = walk(&skin);
    assert!(!clip.tracks[LEFT_LOWER_ARM].translation.times.is_empty());
    assert_arm_is_longer(&skin, &clip);
}

#[test]
fn a_longer_arm_reaches_farther_on_a_borrowed_clip() {
    let (a, b) = (
        rig(Shape::default()),
        rig(Shape {
            height: 1.2,
            axes: Quat::from_rotation_y(0.8),
            ..Shape::default()
        }),
    );
    let none = HumanoidSettings::default();
    let (ma, mb) = (BoneMap::resolve(&a, &none), BoneMap::resolve(&b, &none));
    let borrowed = retarget(&walk(&a), (&a, &ma), (&b, &mb));
    assert!(borrowed.tracks[LEFT_LOWER_ARM].translation.times.is_empty());
    assert_arm_is_longer(&b, &borrowed);
}

#[test]
fn longer_legs_keep_the_lower_foot_on_the_ground_through_a_walk() {
    let skin = rig(Shape::default());
    let lengths = LEGS.map(|b| (b, 1.2));
    let (plain, long) = pair(&skin, &walk(&skin), &lengths);
    for (k, (p, l)) in plain.iter().zip(&long).enumerate() {
        let lower = |j: &[Vec3]| j[LEFT_FOOT].y.min(j[RIGHT_FOOT].y);
        assert!(
            (lower(l) - lower(p)).abs() < 0.01,
            "frame {k}: {} vs {}",
            lower(l),
            lower(p)
        );
        let (thigh, shin) = (p[4].distance(p[3]), l[4].distance(l[3]));
        assert!(
            (shin - 1.2 * thigh).abs() < 1e-4,
            "frame {k}: the thigh is longer"
        );
    }
    assert!(
        long[0][HIPS].y > plain[0][HIPS].y + 0.1,
        "the hips stand higher"
    );
}

#[test]
fn longer_legs_stride_farther_by_the_hip_height_ratio() {
    let skin = rig(Shape::default());
    let (own, _) = travel(&skin, &[]);
    let (long, ratio) = travel(&skin, &LEGS.map(|b| (b, 1.2)));
    assert!(
        ratio > 1.1 && ratio < 1.2,
        "the hips rise by less than the legs: {ratio}"
    );
    assert!(own.position.length() > 0.5, "the walk travels: {own:?}");
    let off = long.position - own.position * ratio;
    assert!(off.length() < 1e-4, "{long:?} vs {ratio} × {own:?}");
    assert_eq!(long.yaw, own.yaw, "the turn is the clip's");
}

#[test]
fn a_crossfade_blends_two_clips_at_the_characters_lengths() {
    let skin = rig(Shape::default());
    let clip = walk(&skin);
    let mut other = walk(&skin);
    other.name = "Reach".into();
    let arm = &mut other.tracks[LEFT_LOWER_ARM].translation.values;
    arm.iter_mut().for_each(|v| *v *= 0.8);
    let reach_at = |lengths: &[(&str, f32)]| {
        let mut scene = Scene::new();
        let owner = character(&mut scene, &skin, &clip, lengths);
        scene
            .world
            .mesh_mut(owner)
            .unwrap()
            .clips
            .push(other.clone());
        let mut anim = scene.world.animator_mut(owner).unwrap();
        anim.base.time = 0.4;
        anim.crossfade("Reach".into(), 0.5);
        anim.base.crossfade_elapsed = 0.25;
        drop(anim);
        let j = joints_at_keeping_time(&mut scene, owner);
        j[LEFT_LOWER_ARM].distance(j[LEFT_UPPER_ARM])
    };
    let (plain, long) = (reach_at(&[]), reach_at(&[("mixamorig:LeftArm", 1.5)]));
    assert!((long - 1.5 * plain).abs() < 1e-4, "{long} vs 1.5 × {plain}");
}
