//! `Ragdoll.GetUp` from a body lying face up or down at a yaw.

mod blend;
mod interrupt;
mod lengths;
mod rigs;
mod root;

use std::cell::RefCell;
use std::rc::Rc;

use glam::{Quat, Vec3};
use rusty::app::GameWorld;
use rusty::asset::{AnimationClip, Interpolation, JointTrack, Track};
use rusty::components::AnimatorComponent;
use rusty::scene::skeleton::{Lie, RagdollOptions};
use rusty::scene::Scene;

use super::rig;

pub const CLIPS: [&str; 2] = ["GetUpBack", "GetUpFront"];
/// Off the origin, so a root placed by convention instead of by the clip shows.
pub const FIRST_HIPS: Vec3 = Vec3::new(0.2, 0.15, -0.3);
/// 0.5 s in ticks.
pub const BLEND: usize = 30;

fn track<T>(values: Vec<T>) -> Track<T> {
    let times = vec![0.0, 0.25, 2.0];
    Track {
        times,
        values,
        interpolation: Interpolation::Linear,
    }
}

/// Lying at 0, standing in the bind pose from 0.25 s, the hips over `FIRST_HIPS`.
fn get_up_clip(name: &str, face_up: bool) -> AnimationClip {
    let skin = rig::skin();
    let lying =
        Quat::from_rotation_x(if face_up { -1.0 } else { 1.0 } * std::f32::consts::FRAC_PI_2);
    let tracks = (0..skin.local_bind.len())
        .map(|slot| {
            let bind = skin.local_bind[slot];
            let (mut stand, mut first) = (bind.translation, (bind.translation, bind.rotation));
            if slot == 0 {
                stand = Vec3::new(FIRST_HIPS.x, stand.y, FIRST_HIPS.z);
                first = (FIRST_HIPS, lying);
            }
            JointTrack {
                translation: track(vec![first.0, stand, stand]),
                rotation: track(vec![first.1, bind.rotation, bind.rotation]),
                ..JointTrack::default()
            }
        })
        .collect();
    let mut clip = AnimationClip {
        name: name.to_string(),
        tracks,
        duration: 0.0,
    };
    clip.recompute_duration();
    clip
}

/// Gives `rig` the clips and an idle Animator, and lays its hips 0.3 up at `at`.
pub fn lay(scene: &mut Scene, rig: u32, at: Vec3, yaw: f32, face_up: bool) {
    let mut mesh = scene.world.mesh_mut(rig).unwrap();
    mesh.clips.push(get_up_clip(CLIPS[0], true));
    mesh.clips.push(get_up_clip(CLIPS[1], false));
    drop(mesh);
    scene
        .world
        .set_animator(rig, Some(AnimatorComponent::default()));
    let pitch = if face_up { -1.0 } else { 1.0 } * std::f32::consts::FRAC_PI_2;
    let hips = rig::bone(scene, rig, "Hips");
    let pose = Quat::from_rotation_y(yaw) * Quat::from_rotation_x(pitch);
    let base = scene.world.world_position(rig);
    scene
        .world
        .set_world_position(hips, base + Vec3::new(at.x, 0.3, at.z));
    scene
        .world
        .set_world_rotation(hips, pose * scene.world.world_rotation(hips));
    scene
        .build_ragdoll(rig, &RagdollOptions::default())
        .unwrap();
}

pub fn fallen(mut scene: Scene, rig: u32) -> GameWorld {
    scene.set_ragdoll(rig, true, |_| None).unwrap();
    let mut gw = crate::play::playing(Rc::new(RefCell::new(scene)), 5.0);
    crate::play::run(&mut gw, 90);
    gw
}

pub fn lying(at: Vec3, yaw: f32, face_up: bool) -> (GameWorld, u32) {
    let mut scene = Scene::new();
    rig::floor(&mut scene);
    let rig = rig::character(&mut scene, Vec3::ZERO, false);
    lay(&mut scene, rig, at, yaw, face_up);
    (fallen(scene, rig), rig)
}

pub fn get_up(gw: &GameWorld, rig: u32) -> Option<Lie> {
    let started = gw.scene().borrow_mut().get_up(rig, CLIPS, 0.5);
    started.ok()
}

pub fn drawn(scene: &Scene, rig: u32) -> Vec<Vec3> {
    let bones = scene.world.mesh(rig).unwrap().skeleton.bones.clone();
    let mut out = Vec::new();
    for b in bones.into_iter().flatten() {
        out.push(scene.world.world_position(b));
        out.extend(scene.hitbox_of(b).map(|h| scene.world.world_position(h)));
    }
    out
}

pub fn assert_close(a: &[Vec3], b: &[Vec3], eps: f32, what: &str) {
    assert_eq!(a.len(), b.len());
    for (i, (p, q)) in a.iter().zip(b).enumerate() {
        assert!(p.abs_diff_eq(*q, eps), "{what}: point {i} at {p}, want {q}");
    }
}
