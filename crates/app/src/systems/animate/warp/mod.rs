//! Unreal's *Skew Warp*: the step's share of the remaining authored travel becomes that share of
//! the remaining offset to the target, measured from where the entity stands.

use glam::{Quat, Vec3};

use crate::animation::root_motion::{wrap_angle, yaw_of};
use crate::animation::Warp;
use rusty_components::RootMotion;

/// Metres: less authored travel left is an in-place clip, whose offset spreads over time.
const IN_PLACE: f32 = 1e-4;
const TURN_IN_PLACE: f32 = 1e-4;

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
mod tests;
