//! Unreal's Pose Snapshot: the fallen pose kept, the root moved under the body, the
//! bones blended into the get-up clip.
use std::collections::BTreeMap;

use glam::{Quat, Vec3};

use super::preset::is_named;
use super::runtime::ease_out;
use crate::Scene;

/// In seconds.
pub const GET_UP_DURATION: f32 = 0.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lie {
    FaceUp,
    FaceDown,
}

impl Lie {
    pub fn name(self) -> &'static str {
        match self {
            Lie::FaceUp => "FaceUp",
            Lie::FaceDown => "FaceDown",
        }
    }
}

/// The first surface a ray down from a point hits, among colliders `accept` lets through.
pub type Ground<'a> = &'a dyn Fn(Vec3, &dyn Fn(u32) -> bool) -> Option<Vec3>;

type Local = (Vec3, Quat);

#[derive(Clone, Debug)]
pub(crate) struct GetUp {
    hips: u32,
    head: Option<u32>,
    fallen: (Vec3, Option<Vec3>),
    snapshot: BTreeMap<u32, Local>,
    /// Bones hanging off no bone, at their fallen world pose: re-expressed under the moved root.
    tops: Vec<(u32, Vec3, Quat)>,
    animated: BTreeMap<u32, Local>,
    elapsed: f32,
    duration: f32,
    placed: bool,
}

impl GetUp {
    pub(super) fn note_animated(&mut self, bone: u32, pose: Local) {
        if let Some(held) = self.animated.get_mut(&bone) {
            *held = pose;
        }
    }

    pub(super) fn holds_any(&self, bones: &[u32]) -> bool {
        bones.iter().any(|b| self.snapshot.contains_key(b))
    }

    pub(super) fn keeps(&mut self, keep: &impl Fn(u32) -> bool) -> bool {
        self.snapshot.retain(|&b, _| keep(b));
        self.animated.retain(|&b, _| keep(b));
        self.tops.retain(|&(b, ..)| keep(b));
        keep(self.hips)
    }
}

impl Scene {
    /// `clips` is face up, face down. The root is placed on the next `pose_get_ups`.
    pub fn get_up(&mut self, id: u32, clips: [&str; 2], duration: f32) -> Result<Lie, String> {
        let owner = self
            .ragdoll_owner(id)
            .ok_or("has no ragdoll (Ragdoll.Build it first)")?;
        if !self.ragdoll_enabled(id) {
            return Err("its ragdoll is not enabled (Ragdoll.Enable it first)".to_string());
        }
        if self.world.animator(owner).is_none() {
            return Err(format!("entity {owner} has no Animator to play a get-up"));
        }
        let bodies = self.ragdoll_bones(owner);
        let root_body = |b: &&u32| {
            self.world
                .joint(**b)
                .is_none_or(|j| j.connected_body.is_none())
        };
        let hips = *bodies
            .iter()
            .find(root_body)
            .ok_or("its ragdoll has no root body")?;
        let lie = self.lie_of(owner, hips);
        let clip = clips[lie as usize];
        let mesh = self.world.mesh(owner).ok_or("has no mesh")?;
        if !mesh.clips.is_empty() && !mesh.clips.iter().any(|c| c.name == clip) {
            return Err(format!("its mesh has no clip '{clip}'"));
        }
        let bones: Vec<u32> = mesh.skeleton.bones.iter().flatten().copied().collect();
        drop(mesh);
        let head = bodies
            .iter()
            .copied()
            .find(|&b| self.world.name(b).is_some_and(|n| is_named(&n, "Head")));
        let get_up = self.snapshot(&bones, hips, head, duration);
        self.set_ragdoll(id, false, |_| None)?;
        if let Some(mut anim) = self.world.animator_mut(owner) {
            anim.play(clip.to_string());
        }
        self.ragdolls.get_ups.insert(owner, get_up);
        Ok(lie)
    }

    fn ragdoll_owner(&self, id: u32) -> Option<u32> {
        self.world.self_and_descendants(id).find(|&e| {
            self.world.mesh(e).is_some_and(|m| {
                m.skin.is_some()
                    && m.skeleton
                        .bones
                        .iter()
                        .flatten()
                        .any(|&b| self.world.has_rigidbody(b))
            })
        })
    }

    fn lie_of(&self, owner: u32, hips: u32) -> Lie {
        let front = self.model_axis_in_mesh(owner, Vec3::Z);
        let bind = self.world.mesh(owner).and_then(|m| {
            let slot = m.skeleton.bones.iter().position(|&b| b == Some(hips))?;
            m.skin.as_ref()?.bind_global.get(slot).copied()
        });
        let in_hips = bind.map_or(front, |m| m.inverse().transform_vector3(front));
        let w = &self.world;
        let up = w.transform_point(hips, in_hips) - w.transform_point(hips, Vec3::ZERO);
        match up.y >= 0.0 {
            true => Lie::FaceUp,
            false => Lie::FaceDown,
        }
    }

    fn snapshot(&self, bones: &[u32], hips: u32, head: Option<u32>, duration: f32) -> GetUp {
        let local = |b: u32| self.world.transform(b).map(|t| (t.position, t.rotation));
        let snapshot = bones.iter().filter_map(|&b| Some((b, local(b)?))).collect();
        let hangs_off_a_bone = |b: u32| self.world.parent_id(b).is_some_and(|p| bones.contains(&p));
        let tops = bones.iter().copied().filter(|&b| !hangs_off_a_bone(b));
        let tops = tops.filter_map(|b| {
            let pose = self.world.world_pose(b)?;
            Some((b, pose.pos, pose.rot))
        });
        let at = |b: u32| self.world.world_position(b);
        GetUp {
            hips,
            head,
            fallen: (at(hips), head.map(at)),
            snapshot,
            tops: tops.collect(),
            animated: BTreeMap::new(),
            elapsed: 0.0,
            duration: match duration.is_finite() {
                true => duration.max(0.0),
                false => GET_UP_DURATION,
            },
            placed: false,
        }
    }

    /// Run after the Animator, before the ragdoll bones are posed.
    pub fn pose_get_ups(&mut self, dt: f32, ground: Ground) {
        let roots: Vec<u32> = self.ragdolls.get_ups.keys().copied().collect();
        for root in roots {
            let Some(mut g) = self.ragdolls.get_ups.remove(&root) else {
                continue;
            };
            match g.placed {
                true => g.elapsed += dt,
                false => self.place_root(root, &mut g, ground),
            }
            self.draw_get_up(&g, ease_out(g.elapsed, g.duration));
            if g.elapsed < g.duration {
                self.ragdolls.get_ups.insert(root, g);
            }
        }
    }

    fn place_root(&mut self, root: u32, g: &mut GetUp, ground: Ground) {
        let local = |b: u32| self.world.transform(b).map(|t| (t.position, t.rotation));
        g.animated = g
            .snapshot
            .keys()
            .filter_map(|&b| Some((b, local(b)?)))
            .collect();
        let w = &self.world;
        let (hips, fallen_hips) = (w.world_position(g.hips), g.fallen.0);
        let turn = match (g.head.map(|h| w.world_position(h)), g.fallen.1) {
            (Some(head), Some(fallen_head)) => yaw_between(head - hips, fallen_head - fallen_hips),
            _ => 0.0,
        };
        let turn = Quat::from_rotation_y(turn);
        let (at, facing) = (w.world_position(root), w.world_rotation(root));
        let mut own: Vec<u32> = w.self_and_descendants(root).collect();
        own.sort_unstable();
        let accept = |id: u32| own.binary_search(&id).is_err();
        let floor = ground(fallen_hips, &accept).map_or(at.y, |p| p.y);
        let mut placed = fallen_hips - turn * (hips - at);
        placed.y = floor;
        self.world.set_world_rotation(root, turn * facing);
        self.world.set_world_position(root, placed);
        for &(b, pos, rot) in &g.tops {
            let under = (
                self.world.local_position_for(b, pos),
                self.world.local_rotation_for(b, rot),
            );
            g.snapshot.insert(b, under);
        }
        g.placed = true;
    }

    fn draw_get_up(&mut self, g: &GetUp, weight: f32) {
        for (&b, &(snap_pos, snap_rot)) in &g.snapshot {
            let Some(&(pos, rot)) = g.animated.get(&b) else {
                continue;
            };
            let pose = (pos.lerp(snap_pos, weight), rot.slerp(snap_rot, weight));
            if let Some(mut t) = self.world.transform_mut(b) {
                (t.position, t.rotation) = pose;
            }
            // A hit reaction blends from what is drawn.
            self.ragdolls.note_animated(b, pose);
        }
    }
}

/// Radians about +Y taking `from` onto `to` seen from above.
fn yaw_between(from: Vec3, to: Vec3) -> f32 {
    let flat = |v: Vec3| Vec3::new(v.x, 0.0, v.z).try_normalize();
    let (Some(a), Some(b)) = (flat(from), flat(to)) else {
        return 0.0;
    };
    (a.z * b.x - a.x * b.z).atan2(a.x * b.x + a.z * b.z)
}

#[cfg(test)]
#[path = "get_up_tests.rs"]
mod tests;
