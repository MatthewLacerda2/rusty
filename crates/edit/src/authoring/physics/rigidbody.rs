use glam::{BVec3, Vec3};

use rusty_components::{CollisionDetection, RigidBodyComponent};
use rusty_scene::rules::sanitize::{clamped, finite3, non_negative};

pub fn set_active(rb: &mut RigidBodyComponent, active: bool) {
    rb.active = active;
}

pub fn set_kinematic(rb: &mut RigidBodyComponent, is_kinematic: bool) {
    rb.is_kinematic = is_kinematic;
}

pub fn set_use_gravity(rb: &mut RigidBodyComponent, use_gravity: bool) {
    rb.use_gravity = use_gravity;
}

/// Set the rigidbody's mass, clamped to `[0.01, 1000.0]` (the editor card's range;
/// the clamp lives HERE, once, so a script set is bounded the same way).
pub fn set_mass(rb: &mut RigidBodyComponent, mass: f32) {
    rb.mass = clamped(mass, 0.01, 1000.0);
}

pub fn set_velocity(rb: &mut RigidBodyComponent, velocity: Vec3) {
    rb.velocity = finite3(velocity);
}

/// Set the rigidbody's angular velocity (radians/sec per axis).
pub fn set_angular_velocity(rb: &mut RigidBodyComponent, angular_velocity: Vec3) {
    rb.angular_velocity = finite3(angular_velocity);
}

/// Set the rigidbody's linear drag (Unity: `Rigidbody.drag`), floored at `0`; a
/// NaN or infinite value is `0` (no damping).
pub fn set_drag(rb: &mut RigidBodyComponent, drag: f32) {
    rb.drag = non_negative(drag);
}

/// Set the rigidbody's angular drag (Unity: `Rigidbody.angularDrag`), floored at
/// `0`; a NaN or infinite value is `0`.
pub fn set_angular_drag(rb: &mut RigidBodyComponent, angular_drag: f32) {
    rb.angular_drag = non_negative(angular_drag);
}

/// Set the world axes the body cannot move along (Unity: `Rigidbody.constraints`,
/// *Freeze Position*).
pub fn set_freeze_position(rb: &mut RigidBodyComponent, axes: BVec3) {
    rb.freeze_position = axes;
}

/// Set the world axes the body cannot turn about (*Freeze Rotation*).
pub fn set_freeze_rotation(rb: &mut RigidBodyComponent, axes: BVec3) {
    rb.freeze_rotation = axes;
}

pub fn set_collision_detection(rb: &mut RigidBodyComponent, mode: CollisionDetection) {
    rb.collision_detection = mode;
}

#[cfg(test)]
mod tests {
    use super::*;

    use rusty_scene::Scene;

    fn scene_with_rb() -> (Scene, u32) {
        let mut scene = Scene::new();
        let id = scene.add_entity("Body".to_string());
        let c = crate::authoring::default_rigidbody();
        scene.world.set_rigidbody(id, Some(c));
        (scene, id)
    }

    #[test]
    fn ops_write_through_with_mass_clamp() {
        let (mut scene, id) = scene_with_rb();
        let mut e = scene.world.rigidbody_mut(id).unwrap();
        set_active(&mut e, false);
        set_kinematic(&mut e, true);
        set_use_gravity(&mut e, false);
        set_mass(&mut e, 5000.0);
        set_velocity(&mut e, Vec3::new(1.0, 2.0, 3.0));
        set_angular_velocity(&mut e, Vec3::new(0.0, 4.0, 0.0));
        set_collision_detection(&mut e, CollisionDetection::Continuous);
        set_drag(&mut e, 2.5);
        set_angular_drag(&mut e, -1.0);
        set_freeze_position(&mut e, BVec3::new(true, false, false));
        set_freeze_rotation(&mut e, BVec3::new(false, true, true));
        let rb = &*e;
        assert!(!rb.active);
        assert!(rb.is_kinematic);
        assert!(!rb.use_gravity);
        assert_eq!(rb.mass, 1000.0, "mass clamps to the upper bound");
        assert_eq!(rb.velocity, Vec3::new(1.0, 2.0, 3.0));
        assert_eq!(rb.angular_velocity, Vec3::new(0.0, 4.0, 0.0));
        assert_eq!(rb.collision_detection, CollisionDetection::Continuous);
        assert_eq!(
            (rb.drag, rb.angular_drag),
            (2.5, 0.0),
            "a negative drag is 0"
        );
        assert_eq!(rb.freeze_position, BVec3::new(true, false, false));
        assert_eq!(rb.freeze_rotation, BVec3::new(false, true, true));
    }

    #[test]
    fn non_finite_inputs_take_the_fallback() {
        let (mut scene, id) = scene_with_rb();
        let mut e = scene.world.rigidbody_mut(id).unwrap();
        set_mass(&mut e, f32::NAN);
        set_velocity(&mut e, Vec3::new(1.0, f32::NAN, f32::NEG_INFINITY));
        set_drag(&mut e, f32::NAN);
        set_angular_drag(&mut e, f32::INFINITY);
        assert_eq!(e.mass, 0.01);
        assert_eq!(
            (e.drag, e.angular_drag),
            (0.0, 0.0),
            "a non-finite drag is 0"
        );
        assert_eq!(e.velocity, Vec3::ZERO, "a velocity is refused whole");
    }
}
