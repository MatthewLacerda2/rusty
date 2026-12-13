mod blend_tree;
mod clip;
mod events;
pub(crate) mod graph;
mod layers;
mod montage;
mod motion;
pub(crate) mod root_motion;
mod states;
mod sync;

pub use events::{Crossed, END_EVENT};
pub use motion::Pose;
pub use states::state_callbacks;

use layers::{compose, mask_slots, LayerPose};
use motion::MotionContext;
pub use root_motion::Warp;
use root_motion::{stack_warps, RootBone};
use rusty_asset::animation_graph::{AnimationGraph, GraphLayer, LayerBlending};
use rusty_asset::mesh_data::{JointTransform, SkinData};
use rusty_components::{
    AnimatorComponent, MeshComponent, Playback, RootMotion, TransformComponent,
};

pub fn bone_writes(
    anim: &AnimatorComponent,
    mesh: &MeshComponent,
    graph: Option<&AnimationGraph>,
) -> Vec<(u32, TransformComponent)> {
    let Some((skin, mut pose)) = sample_pose(anim, mesh, graph) else {
        return Vec::new();
    };
    // Lengths before the root motion is stripped, so the hips' held height is the character's.
    if let Some(lengths) = anim.bone_lengths.lengthened(skin, &anim.root_bone) {
        lengths.apply(&mut pose);
    }
    if anim.apply_root_motion {
        if let Some(bone) = RootBone::of(skin, anim) {
            bone.strip(skin, &mut pose);
        }
    }
    let bones = &mesh.skeleton.bones;
    if bones.len() != pose.len() {
        return Vec::new();
    }
    pose.into_iter()
        .enumerate()
        .filter_map(|(slot, local)| Some((bones[slot]?, bone_local(skin, slot, local?))))
        .collect()
}

/// A root joint's bone hangs off the skinned entity, so the root offset (an `Armature` node) is
/// folded in; any other bone takes the joint's TRS as is.
fn bone_local(skin: &SkinData, slot: usize, local: JointTransform) -> TransformComponent {
    if skin.parents.get(slot).copied().flatten().is_some() {
        return TransformComponent {
            position: local.translation,
            rotation: local.rotation,
            scale: local.scale,
        };
    }
    TransformComponent::from_matrix(skin.root_offset(slot) * local.matrix())
}

pub fn sample_pose<'m>(
    anim: &AnimatorComponent,
    mesh: &'m MeshComponent,
    graph: Option<&AnimationGraph>,
) -> Option<(&'m SkinData, Pose)> {
    let skin = mesh.skin.as_ref().filter(|_| !mesh.clips.is_empty())?;
    let context = |layer: usize| MotionContext {
        clips: &mesh.clips,
        machine: graph.and_then(|g| g.machine(layer)),
        parameters: &anim.parameters,
    };
    let mut pose = context(0)
        .sample(skin, &anim.base, false)
        .unwrap_or_else(|| vec![None; skin.local_bind.len()]);
    let layers = graph.map_or(&[][..], |g| &g.layers[..]);
    for (i, (layer, state)) in layers.iter().zip(&anim.layers).enumerate() {
        let weight = state.weight;
        let ctx = context(i + 1);
        let Some(top) = ctx
            .sample(skin, &state.playback, false)
            .filter(|_| weight > 0.0)
        else {
            continue;
        };
        let reference = match layer.blending {
            LayerBlending::Additive => ctx.sample(skin, &state.playback, true).unwrap_or_default(),
            LayerBlending::Override => Vec::new(),
        };
        let mask = mask_slots(skin, &layer.mask);
        let layer_pose = LayerPose {
            blending: layer.blending,
            weight,
            mask: &mask,
            pose: &top,
            reference: &reference,
        };
        compose(&mut pose, &layer_pose, &skin.local_bind);
    }
    montage::compose(&mut pose, skin, &mesh.clips, &anim.montages);
    Some((skin, pose))
}

/// A test hook: [`step`]'s events alone, for this crate's tests.
pub fn advance(
    anim: &mut AnimatorComponent,
    mesh: Option<&MeshComponent>,
    graph: Option<&AnimationGraph>,
    dt: f32,
) -> Vec<Crossed> {
    step(anim, mesh, graph, dt).events
}

#[derive(Debug, Default)]
pub struct Stepped {
    pub events: Vec<Crossed>,
    pub root: Option<RootMotion>,
    pub warps: Vec<Warp>,
}

pub fn step(
    anim: &mut AnimatorComponent,
    mesh: Option<&MeshComponent>,
    graph: Option<&AnimationGraph>,
    dt: f32,
) -> Stepped {
    let skin = mesh.and_then(|m| m.skin.as_ref());
    if let Some(skin) = skin {
        anim.bone_lengths.resolve(skin, &anim.root_bone);
    }
    let mut stepped = step_playheads(anim, mesh, graph, dt);
    let stride = skin.and_then(|s| anim.bone_lengths.lengthened(s, &anim.root_bone));
    if let Some(ratio) = stride.map(|l| l.ratio()) {
        stepped.root = stepped.root.map(|m| lengthen(m, ratio));
        stepped.warps = stepped
            .warps
            .into_iter()
            .map(|w| w.lengthen(ratio))
            .collect();
    }
    stepped
}

fn step_playheads(
    anim: &mut AnimatorComponent,
    mesh: Option<&MeshComponent>,
    graph: Option<&AnimationGraph>,
    dt: f32,
) -> Stepped {
    let clips = mesh.map_or(&[][..], |m| &m.clips[..]);
    sync::place_pending(anim, clips, graph);
    if !anim.is_running() {
        return Stepped::default();
    }
    let skin = mesh.and_then(|m| m.skin.as_ref());
    let bone = skin.and_then(|s| RootBone::of(s, anim));
    let AnimatorComponent {
        base,
        layers,
        parameters,
        speed,
        warp_targets,
        ..
    } = anim;
    let context = |layer: usize| MotionContext {
        clips,
        machine: graph.and_then(|g| g.machine(layer)),
        parameters,
    };
    let rooted = skin.zip(bone.as_ref());
    let advance_layer = |playback: &mut Playback, layer: usize| {
        let ctx = context(layer);
        let before = ctx.before_step(playback, bone.is_some());
        let (events, step) = ctx.advance(playback, dt, *speed, layer);
        let root = before.zip(rooted);
        let root = root.and_then(|(b, (s, bone))| ctx.playback_root(s, bone, playback, step, &b));
        let warp = rooted.and_then(|r| ctx.node_warp(r, playback, step, warp_targets));
        (events, root, warp)
    };
    let (mut events, mut root, warp) = advance_layer(base, 0);
    let mut warps: Vec<Warp> = warp.into_iter().collect();
    let graph_layers = graph.map_or(&[][..], |g| &g.layers[..]);
    for (i, state) in layers.iter_mut().enumerate() {
        let (layer_events, layer_root, top) = advance_layer(&mut state.playback, i + 1);
        events.extend(layer_events.into_iter().filter(|_| state.weight > 0.0));
        let covering = covering(graph_layers.get(i), rooted, state.weight);
        if let (Some(delta), Some(layer)) = (layer_root, covering) {
            stack_layer((&mut root, &mut warps), (delta, top), layer, state.weight);
        }
    }
    // Montage layer indices start past the base layer (0) and every extra layer (1 to len).
    let (base, into) = (graph_layers.len() + 1, (&mut root, &mut warps));
    events.extend(montage::step(anim, clips, dt, base, rooted, into));
    events::sort(&mut events);
    Stepped {
        events,
        root,
        warps,
    }
}

fn stack_layer(
    (root, warps): (&mut Option<RootMotion>, &mut Vec<Warp>),
    (delta, top): (RootMotion, Option<Warp>),
    layer: &GraphLayer,
    weight: f32,
) {
    *root = Some(stack(
        root.unwrap_or_default(),
        delta,
        layer.blending,
        weight,
    ));
    stack_warps(warps, top, layer.blending, weight);
}

/// Its mask covers the root bone.
fn covering<'g>(
    layer: Option<&'g GraphLayer>,
    rooted: Option<(&SkinData, &RootBone)>,
    weight: f32,
) -> Option<&'g GraphLayer> {
    let (skin, bone) = rooted?;
    layer.filter(|l| weight > 0.0 && mask_slots(skin, &l.mask).get(bone.slot()) == Some(&true))
}

/// The stride follows the legs: root motion is the hips track's travel, which the lengths
/// scale by the hip-height ratio. The turn is the clip's.
fn lengthen(motion: RootMotion, ratio: f32) -> RootMotion {
    RootMotion {
        position: motion.position * ratio,
        yaw: motion.yaw,
    }
}

fn stack(below: RootMotion, delta: RootMotion, blending: LayerBlending, weight: f32) -> RootMotion {
    let weight = weight.clamp(0.0, 1.0);
    match blending {
        LayerBlending::Override => below.lerp(delta, weight),
        LayerBlending::Additive => below.add_scaled(delta, weight),
    }
}

pub fn blend_poses(from: &[JointTransform], to: &[JointTransform], t: f32) -> Vec<JointTransform> {
    let t = t.clamp(0.0, 1.0);
    from.iter()
        .zip(to.iter())
        .map(|(a, b)| blend_joint(*a, *b, t))
        .collect()
}

fn blend_joint(a: JointTransform, b: JointTransform, t: f32) -> JointTransform {
    JointTransform {
        translation: a.translation.lerp(b.translation, t),
        rotation: a.rotation.slerp(b.rotation, t),
        scale: a.scale.lerp(b.scale, t),
    }
}

#[cfg(test)]
mod bounds_tests;
#[cfg(test)]
mod clamp_tests;
#[cfg(test)]
mod dominant_tests;
#[cfg(test)]
mod end_resolve_tests;
#[cfg(test)]
mod end_tests;
#[cfg(test)]
mod layer_tests;
#[cfg(test)]
mod lengths_bits_tests;
#[cfg(test)]
mod lengths_tests;
#[cfg(test)]
mod mirrored_tests;
#[cfg(test)]
mod nested_pose_tests;
#[cfg(test)]
mod playhead_tests;
#[doc(hidden)]
pub mod posed;
#[cfg(test)]
pub(crate) mod test_lengths;
#[cfg(test)]
pub(crate) mod test_rig;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tree_tests;
