use glam::{Quat, Vec3};

use super::introspection::SpatialResult;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Listener {
    pub position: Vec3,
    pub right: Vec3,
    pub up: Vec3,
}

impl Listener {
    /// `up` is squared against `right`.
    pub fn new(position: Vec3, right: Vec3, up: Vec3) -> Self {
        let right = right.try_normalize().unwrap_or(Vec3::X);
        let up = up.reject_from_normalized(right);
        let up = up.try_normalize().unwrap_or(Vec3::Y);
        Self {
            position,
            right,
            up,
        }
    }

    pub fn from_transform(position: Vec3, rotation: Quat) -> Self {
        Self::new(position, rotation * Vec3::X, rotation * Vec3::Y)
    }
}

/// Metres within which pan fades to centre (Unreal's *Non-Spatialized Radius*):
/// a head and a sprinting step, so a shot at the eye, resolved against last
/// frame's listener, does not swap speakers.
pub const NEAR_FIELD_RADIUS: f32 = 0.5;

/// (right, up, ahead), shortened in the near field.
pub fn direction(listener: &Listener, source_pos: Vec3) -> Vec3 {
    let to_source = source_pos - listener.position;
    let Some(dir) = to_source.try_normalize() else {
        return Vec3::ZERO;
    };
    let ahead = listener.up.cross(listener.right);
    let near = (to_source.length() / NEAR_FIELD_RADIUS).min(1.0);
    Vec3::new(
        dir.dot(listener.right),
        dir.dot(listener.up),
        dir.dot(ahead),
    ) * near
}

/// Flat to `initial`, linear down to `0` at `final`; a hard cutoff if `final <= initial`.
pub(crate) fn distance_rolloff(distance: f32, initial: f32, final_dist: f32) -> f32 {
    if distance <= initial {
        return 1.0;
    }
    if distance >= final_dist {
        return 0.0;
    }
    let band = final_dist - initial;
    if band <= 0.0 {
        return 0.0;
    }
    1.0 - (distance - initial) / band
}

pub fn resolve(
    listener: &Listener,
    source_pos: Vec3,
    volume: f32,
    spatial_blend: f32,
    initial_distance: f32,
    final_distance: f32,
) -> SpatialResult {
    let volume = volume.max(0.0);
    let blend = spatial_blend.clamp(0.0, 1.0);

    let to_source = source_pos - listener.position;
    let distance = to_source.length();

    let rolloff = distance_rolloff(distance, initial_distance, final_distance);
    let spatial_gain = volume * rolloff;
    let pan = match to_source.try_normalize() {
        None => 0.0,
        Some(dir) => listener.right.dot(dir).clamp(-1.0, 1.0),
    } * (distance / NEAR_FIELD_RADIUS).min(1.0);

    let gain = volume + (spatial_gain - volume) * blend;
    let pan = pan * blend;

    SpatialResult { gain, pan }
}

#[cfg(test)]
#[path = "spatial_tests.rs"]
mod spatial_tests;
