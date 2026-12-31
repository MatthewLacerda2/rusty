//! Test hooks for the bone-length tests: a character on the humanoid rig fixture, posed through
//! `bone_writes`, and its walk's root motion through `step`.

use glam::Vec3;

use super::bone_writes;
use rusty_asset::humanoid::rig_fixture::walk;
use rusty_asset::mesh_data::SkinData;
use rusty_asset::AnimationClip;
use rusty_components::{AnimatorComponent, MeshComponent, Motion, RootMotion};
use rusty_scene::Scene;

pub const LEGS: [&str; 4] = [
    "mixamorig:LeftUpLeg",
    "mixamorig:LeftLeg",
    "mixamorig:RightUpLeg",
    "mixamorig:RightLeg",
];
pub const RIGHT_FOOT: usize = 8;
pub const TIMES: usize = 9;

pub fn character(
    scene: &mut Scene,
    skin: &SkinData,
    clip: &AnimationClip,
    lengths: &[(&str, f32)],
) -> u32 {
    let owner = scene.add_entity("Robot".to_string());
    let mesh = MeshComponent {
        bind_palette: skin.bind_palette(),
        skin: Some(skin.clone()),
        clips: vec![clip.clone()],
        ..MeshComponent::new("Asset", Vec::new(), Vec::new())
    };
    scene.world.set_mesh(owner, Some(mesh));
    scene.sync_skeleton(owner);
    let mut anim = AnimatorComponent {
        is_playing: true,
        ..Default::default()
    };
    anim.base.play(Motion::Clip(&clip.name));
    anim.base.loop_clip = true;
    scene.world.set_animator(owner, Some(anim));
    for (bone, factor) in lengths {
        scene
            .set_bone_length(owner, bone, *factor)
            .expect("a bone of the rig");
    }
    owner
}

/// Every joint's position in the entity's space at `time`, through `bone_writes`.
pub fn joints_at(scene: &mut Scene, owner: u32, time: f32) -> Vec<Vec3> {
    scene
        .world
        .animator_mut(owner)
        .expect("an animator")
        .base
        .time = time;
    joints_at_keeping_time(scene, owner)
}

/// Every joint's position at the animator's playheads as they stand.
pub fn joints_at_keeping_time(scene: &mut Scene, owner: u32) -> Vec<Vec3> {
    let anim = scene.world.animator(owner).expect("an animator").clone();
    let mesh = scene.world.mesh(owner).expect("a mesh").clone();
    for (bone, local) in bone_writes(&anim, &mesh, None).expect("a pose") {
        *scene.world.transform_mut(bone).expect("a bone") = local;
    }
    let bones = mesh
        .skeleton
        .bones
        .iter()
        .map(|b| b.expect("every bone is live"));
    bones.map(|b| scene.world.world_position(b)).collect()
}

pub fn frames(scene: &mut Scene, owner: u32, clip: &AnimationClip) -> Vec<Vec<Vec3>> {
    let at = |k: usize| clip.duration * k as f32 / (TIMES - 1) as f32;
    (0..TIMES).map(|k| joints_at(scene, owner, at(k))).collect()
}

pub fn pair(
    skin: &SkinData,
    clip: &AnimationClip,
    lengths: &[(&str, f32)],
) -> (Vec<Vec<Vec3>>, Vec<Vec<Vec3>>) {
    let mut scene = Scene::new();
    let plain = character(&mut scene, skin, clip, &[]);
    let long = character(&mut scene, skin, clip, lengths);
    (
        frames(&mut scene, plain, clip),
        frames(&mut scene, long, clip),
    )
}

pub fn travel(skin: &SkinData, lengths: &[(&str, f32)]) -> (RootMotion, f32) {
    let mut scene = Scene::new();
    let owner = character(&mut scene, skin, &walk(skin), lengths);
    let mut anim = scene.world.animator(owner).expect("an animator").clone();
    anim.apply_root_motion = true;
    let mesh = scene.world.mesh(owner).expect("a mesh").clone();
    let ratio = (anim
        .bone_lengths
        .lengthened(mesh.skin.as_ref().expect("skinned"), ""))
    .map_or(1.0, |l| l.ratio());
    let steps = (0..60).map(|_| {
        super::step(&mut anim, Some(&mesh), None, 1.0 / 60.0)
            .root
            .unwrap_or_default()
    });
    (steps.fold(RootMotion::ZERO, |a, m| a.then(m)), ratio)
}

pub fn bits(frames: &[Vec<Vec3>]) -> Vec<u32> {
    frames
        .iter()
        .flatten()
        .flat_map(|v| v.to_array().map(f32::to_bits))
        .collect()
}
