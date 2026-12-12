//! The rest pose of the bones no clip poses, so the editor shows the build.

use super::sync::rest_local;
use crate::Scene;
use rusty_components::root_chain;
use rusty_ecs::World;

impl Scene {
    /// `Animator.SetBoneLength`: see [`set_bone_length`].
    pub fn set_bone_length(&mut self, owner: u32, bone: &str, factor: f32) -> Result<(), String> {
        set_bone_length(&mut self.world, owner, bone, factor)
    }

    pub(super) fn settle_bone_lengths(&mut self, owner: u32) {
        settle_bone_lengths(&mut self.world, owner);
    }
}

/// Moves the rest of the bones the factor changes: `bone`'s children and the root bone.
/// A refused factor or bone changes nothing.
pub fn set_bone_length(
    world: &mut World,
    owner: u32,
    bone: &str,
    factor: f32,
) -> Result<(), String> {
    let skin = world.mesh(owner).and_then(|m| m.skin.clone());
    let skin = skin.ok_or_else(|| format!("entity {owner} has no skinned mesh"))?;
    let Some(slot) = skin.names.iter().position(|n| n == bone) else {
        return Err(format!("entity {owner}'s skeleton has no bone '{bone}'"));
    };
    let mut anim = world
        .animator_mut(owner)
        .ok_or_else(|| format!("entity {owner} has no Animator"))?;
    if anim.bone_lengths.get(bone) == factor {
        return Ok(()); // a mutable borrow alone stamps nothing
    }
    anim.bone_lengths.set(bone, factor)?;
    drop(anim);
    let children = |s: usize| skin.parents.get(s).copied().flatten() == Some(slot);
    let changed: Vec<usize> = (0..skin.local_bind.len())
        .filter(|&s| children(s))
        .collect();
    place_lengthened_rest(world, owner, &changed);
    Ok(())
}

/// Only the position moves: a length is an offset.
fn place_lengthened_rest(world: &mut World, owner: u32, slots: &[usize]) {
    let Some(mesh) = world.mesh(owner) else {
        return;
    };
    let (Some(skin), bones) = (mesh.skin.clone(), mesh.skeleton.bones.clone()) else {
        return;
    };
    drop(mesh);
    let Some(anim) = world.animator(owner) else {
        return;
    };
    let root = root_chain(&skin, &anim.root_bone).and_then(|c| c.last().copied());
    let lengths = anim
        .bone_lengths
        .lengthened(&skin, &anim.root_bone)
        .map(|l| l.into_owned());
    drop(anim);
    let mut slots = slots.to_vec();
    slots.extend(root.filter(|r| !slots.contains(r)));
    for slot in slots {
        let rest = rest_local(&skin, slot);
        let position = match (&lengths, skin.local_bind.get(slot)) {
            (Some(l), Some(local)) if l.moves(slot) => {
                let local = l.joint(slot, *local);
                skin.root_offset(slot).transform_point3(local.translation)
            }
            _ => rest.position,
        };
        let Some(bone) = bones.get(slot).copied().flatten() else {
            continue;
        };
        let same = world
            .transform(bone)
            .is_some_and(|t| t.position == position);
        if !same {
            if let Some(mut t) = world.transform_mut(bone) {
                t.position = position;
            }
        }
    }
}

/// After a load or a stamp.
fn settle_bone_lengths(world: &mut World, owner: u32) {
    let Some(skin) = world.mesh(owner).and_then(|m| m.skin.clone()) else {
        return;
    };
    if world
        .animator(owner)
        .is_none_or(|a| a.bone_lengths.is_empty())
    {
        return;
    }
    let missing = match world.animator_mut(owner) {
        Some(mut a) => a.bone_lengths.drop_missing(&skin),
        None => return,
    };
    for name in missing {
        log::warn!(
            "[Asset] entity {owner}: the skeleton has no bone '{name}' any more; \
                 its saved bone length was dropped."
        );
    }
    let all: Vec<usize> = (0..skin.local_bind.len()).collect();
    let moved = world.animator(owner).and_then(|a| {
        let l = a.bone_lengths.lengthened(&skin, &a.root_bone)?;
        Some(
            all.iter()
                .copied()
                .filter(|&s| l.moves(s))
                .collect::<Vec<_>>(),
        )
    });
    place_lengthened_rest(world, owner, &moved.unwrap_or_default());
}
