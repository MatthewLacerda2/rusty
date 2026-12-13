//! Motion warping's measure; `systems::animate::warp` skews it onto the target.

use rusty_asset::anim_data::AnimationClip;
use rusty_asset::animation_graph::{LayerBlending, WarpWindow};
use rusty_asset::mesh_data::SkinData;
use rusty_components::{
    Bounds, Motion, Playback, Playhead, RootMotion, Step, WarpTarget, WarpTargets,
};

use super::super::motion::MotionContext;
use super::RootBone;

/// Read as root motion is: the mover's frame, after *Bake Into Pose* and the bone lengths.
#[derive(Clone, Debug, PartialEq)]
pub struct Warp {
    pub target: WarpTarget,
    /// This step's part inside the window.
    pub authored: RootMotion,
    /// That part's start to the window's end.
    pub remaining: RootMotion,
    pub share: f32,
    /// Its share of the step's root motion.
    pub weight: f32,
    /// Not baked into the pose.
    pub travels: bool,
    pub turns: bool,
}

impl Warp {
    pub fn lengthen(self, ratio: f32) -> Self {
        let scale = |m: RootMotion| RootMotion {
            position: m.position * ratio,
            yaw: m.yaw,
        };
        Self {
            authored: scale(self.authored),
            remaining: scale(self.remaining),
            ..self
        }
    }
}

/// As `animation::stack` stacks root motion.
pub fn stack_warps(warps: &mut Vec<Warp>, top: Option<Warp>, blending: LayerBlending, weight: f32) {
    let weight = weight.clamp(0.0, 1.0);
    if blending == LayerBlending::Override {
        warps.iter_mut().for_each(|w| w.weight *= 1.0 - weight);
        warps.retain(|w| w.weight > 0.0);
    }
    let top = top.map(|t| Warp {
        weight: t.weight * weight,
        ..t
    });
    warps.extend(top.filter(|t| t.weight > 0.0));
}

pub struct Played<'a> {
    pub skin: &'a SkinData,
    pub bone: &'a RootBone,
    pub clip: &'a AnimationClip,
    pub weight: f32,
}

impl Played<'_> {
    /// A window without a target samples nothing.
    pub fn warp(
        &self,
        windows: &[WarpWindow],
        targets: &WarpTargets,
        span: (f32, f32),
    ) -> Option<Warp> {
        if targets.is_empty() || self.weight <= 0.0 || span.1 <= span.0 {
            return None;
        }
        windows.iter().find_map(|window| {
            // Past the clip's end it ends with the clip.
            let end = window.end.min(self.clip.duration);
            let (from, to) = (span.0.max(window.start), span.1.min(end));
            let target = targets.get(&window.name).filter(|_| to > from)?;
            let piece = |a, b| {
                self.bone
                    .travel(self.skin, self.clip, Bounds::Open, 1.0, (a, b))
            };
            Some(Warp {
                target: target.clone(),
                authored: piece(from, to),
                remaining: piece(from, end),
                share: (to - from) / (end - from),
                weight: self.weight.clamp(0.0, 1.0),
                travels: !self.bone.bake.position_xz,
                turns: !self.bone.bake.rotation,
            })
        })
    }

    /// A looping clip's unwrapped `span`.
    fn on_bounds(
        &self,
        windows: &[WarpWindow],
        targets: &WarpTargets,
        bounds: Bounds,
        span: (f32, f32),
    ) -> Option<Warp> {
        match bounds {
            Bounds::Wrap(length) => {
                let lap = (span.0 / length).floor() * length;
                let this = (span.0 - lap, span.1 - lap);
                let next = (this.0 - length, this.1 - length);
                self.warp(windows, targets, this)
                    .or_else(|| self.warp(windows, targets, next))
            }
            Bounds::Clamp(end) => {
                let span = (span.0.clamp(0.0, end), span.1.clamp(0.0, end));
                self.warp(windows, targets, span)
            }
            Bounds::Open => self.warp(windows, targets, span),
        }
    }
}

impl MotionContext<'_> {
    /// A crossfade's outgoing side never warps.
    pub fn node_warp(
        &self,
        (skin, bone): (&SkinData, &RootBone),
        playback: &Playback,
        step: Step,
        targets: &WarpTargets,
    ) -> Option<Warp> {
        if targets.is_empty() {
            return None;
        }
        let Motion::Clip(name) = playback.motion() else {
            return None;
        };
        let node = playback.current_node.as_deref();
        let node = node.and_then(|n| self.machine?.node(n));
        let node =
            node.filter(|n| !n.warps.is_empty() && n.blend_tree.is_none() && n.clip == name)?;
        let clip = self.clip(name).filter(|c| bone.keyed_by(c))?;
        let weight = match playback.is_crossfading() {
            true => playback.crossfade_weight(),
            false => 1.0,
        };
        let played = Played {
            skin,
            bone,
            clip,
            weight,
        };
        let bounds = Playhead::clip(clip.duration).bounds(playback.loop_clip);
        played.on_bounds(&node.warps, targets, bounds, step.span)
    }
}
