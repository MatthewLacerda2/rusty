use glam::{Quat, Vec3};

use super::{game_camera_from_scene, held_fov, main_camera, Camera, MAX_PITCH, VERTICAL_EPSILON};
use crate::Scene;

/// Below this many degrees a roll reads as none: an upright camera's tilt is rounding.
const ROLL_EPSILON: f32 = 1e-3;

pub fn sync_pose_from_scene(camera: &mut Camera, scene: &Scene) {
    let view = game_camera_from_scene(camera, scene);
    (camera.position, camera.yaw, camera.pitch, camera.up) =
        (view.position, view.yaw, view.pitch, view.up);
}

pub fn set_view_position(camera: &mut Camera, scene: &mut Scene, position: Vec3) {
    camera.position = position;
    if let Some(id) = main_camera(scene) {
        scene.world.set_world_position(id, position);
    }
}

/// Sets yaw, pitch and roll (degrees); a caller changing one angle passes the current roll.
pub fn set_view_orientation(
    camera: &mut Camera,
    scene: &mut Scene,
    yaw: f32,
    pitch: f32,
    roll: f32,
) {
    let pitch = pitch.clamp(-MAX_PITCH, MAX_PITCH);
    (camera.yaw, camera.pitch) = (yaw, pitch);
    camera.up = up_for_roll(camera.forward(), roll);
    if let Some(id) = main_camera(scene) {
        scene
            .world
            .set_world_rotation(id, look_rotation(yaw, pitch, roll));
    }
}

pub fn set_view_fov(camera: &mut Camera, scene: &mut Scene, fov: f32) {
    camera.fov = held_fov(fov);
    if let Some(mut c) = main_camera(scene).and_then(|id| scene.world.camera_mut(id)) {
        c.fov = held_fov(fov);
    }
}

/// Inverse of `yaw_pitch_from_matrix`: an entity looks down -Z. Roll turns about the view axis.
pub fn look_rotation(yaw: f32, pitch: f32, roll: f32) -> Quat {
    Quat::from_rotation_y((-90.0 - yaw).to_radians())
        * Quat::from_rotation_x(pitch.to_radians())
        * Quat::from_rotation_z(roll.to_radians())
}

/// Level Y and the right it gives for `forward`; `None` when vertical.
fn upright(forward: Vec3) -> Option<(Vec3, Vec3)> {
    if forward.x.hypot(forward.z) < VERTICAL_EPSILON {
        return None;
    }
    let level = (Vec3::Y - forward * forward.y).normalize();
    Some((level, forward.cross(level)))
}

/// Degrees `up` leans about `forward`, `-180..180`, in `Transform`'s sign; zero when vertical.
pub fn roll_of_up(forward: Vec3, up: Vec3) -> f32 {
    let Some((level, right)) = upright(forward) else {
        return 0.0;
    };
    let roll = (-up.dot(right)).atan2(up.dot(level)).to_degrees();
    if roll.abs() < ROLL_EPSILON {
        0.0
    } else {
        roll
    }
}

/// The up `roll` degrees about `forward` gives; exactly Y when unrolled or vertical.
pub fn up_for_roll(forward: Vec3, roll: f32) -> Vec3 {
    match upright(forward) {
        Some((level, right)) if roll != 0.0 => {
            let r = roll.to_radians();
            level * r.cos() - right * r.sin()
        }
        _ => Vec3::Y,
    }
}

#[cfg(test)]
#[path = "view_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "roll_tests.rs"]
mod roll_tests;
