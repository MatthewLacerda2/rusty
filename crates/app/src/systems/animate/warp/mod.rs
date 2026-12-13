//! Unreal's *Skew Warp*: the step's share of the remaining authored travel becomes that share of
//! the remaining offset to the target, measured from where the entity stands.

use glam::{Quat, Vec3};

use crate::animation::root_motion::{wrap_angle, yaw_of};
use crate::animation::Warp;
use rusty_components::{AnimatorComponent, RootMotion};

/// Metres: less authored travel left is an in-place clip, whose offset spreads over time.
const IN_PLACE: f32 = 1e-4;
const TURN_IN_PLACE: f32 = 1e-4;

/// The step's world-space `motion`, warped by each of `warps` when root motion `applies`; else a
/// window's name, to warn of once, until root motion is on again.
pub(super) fn apply(
    anim: &mut AnimatorComponent,
    warps: Vec<Warp>,
    (motion, applies): (RootMotion, bool),
    world: impl Fn(RootMotion) -> RootMotion,
    origin: (Vec3, Quat),
) -> (RootMotion, Option<String>) {
    let state = &mut anim.root_motion;
    let Some(first) = warps.first() else {
        state.warned_warp &= !applies;
        return (motion, None);
    };
    if !applies {
        let warn = !std::mem::replace(&mut state.warned_warp, true);
        return (motion, warn.then(|| first.target.name.clone()));
    }
    state.warned_warp = false;
    // Each warp skews its own weighted share of the step, so their corrections add.
    let corrections = warps.into_iter().map(|warp| {
        let warp = Warp {
            authored: world(warp.authored),
            remaining: world(warp.remaining),
            ..warp
        };
        let out = warped(motion, &warp, origin);
        (out.position - motion.position, out.yaw - motion.yaw)
    });
    let (position, yaw) = corrections.fold((Vec3::ZERO, 0.0), |a, c| (a.0 + c.0, a.1 + c.1));
    let out = RootMotion {
        position: motion.position + position,
        yaw: motion.yaw + yaw,
    };
    (out, None)
}

/// All world space.
pub(super) fn warped(
    motion: RootMotion,
    warp: &Warp,
    (origin, facing): (Vec3, Quat),
) -> RootMotion {
    let mut out = motion;
    if warp.travels {
        let offset = warp.target.position - origin;
        let offset = Vec3::new(offset.x, 0.0, offset.z);
        let step = skew(
            warp.authored.position,
            warp.remaining.position,
            offset,
            warp.share,
        );
        out.position += (step - warp.authored.position) * warp.weight;
    }
    if let Some(yaw) = warp.target.yaw.filter(|_| warp.turns) {
        let left = wrap_angle(yaw - yaw_of(facing));
        let (step, rest) = (warp.authored.yaw, warp.remaining.yaw);
        let turn = match rest.abs() > TURN_IN_PLACE {
            true => left * (step / rest),
            false => left * warp.share,
        };
        out.yaw += (turn - step) * warp.weight;
    }
    match out.position.is_finite() && out.yaw.is_finite() {
        true => out,
        false => motion,
    }
}

/// Sideways travel is kept: it sums to nothing by the window's end.
fn skew(step: Vec3, remaining: Vec3, offset: Vec3, share: f32) -> Vec3 {
    let length = remaining.length();
    if length <= IN_PLACE {
        return offset * share;
    }
    let along = remaining / length;
    let forward = step.dot(along);
    offset * (forward / length) + (step - along * forward)
}

#[cfg(test)]
mod edge_tests;
#[cfg(test)]
mod lengths_tests;
#[cfg(test)]
mod life_tests;
#[cfg(test)]
mod rig;
#[cfg(test)]
mod stack_tests;
#[cfg(test)]
mod tests;
