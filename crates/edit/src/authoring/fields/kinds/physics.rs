use glam::Vec2;

use super::super::table::{inspect, op, ro, with};
use crate::authoring::{
    physics::breakable, physics::character_controller as cc, physics::collider, physics::joint,
    physics::rigidbody as rb,
};
use rusty_components::{
    BreakableComponent, CharacterControllerComponent, ColliderComponent, JointComponent,
    RigidBodyComponent,
};

inspect! {
    RigidBodyComponent => rigidbody, rigidbody_mut, &[
        op!("active", rb::set_active),
        op!("is_kinematic", rb::set_kinematic),
        op!("mass", rb::set_mass),
        op!("velocity", rb::set_velocity),
        op!("angular_velocity", rb::set_angular_velocity),
        op!("use_gravity", rb::set_use_gravity),
        op!("collision_detection", rb::set_collision_detection),
        op!("drag", rb::set_drag),
        op!("angular_drag", rb::set_angular_drag),
        op!("freeze_position", rb::set_freeze_position),
        op!("freeze_rotation", rb::set_freeze_rotation),
    ];
    ColliderComponent => collider, collider_mut, &[
        op!("active", collider::set_active),
        op!("shape", collider::set_shape),
        op!("is_trigger", collider::set_trigger),
        op!("material", collider::set_material),
        with!("material_asset", |c, v: Option<String>| collider::set_material_asset(c, v)?),
        ro!("shared_mesh", "kept from the Mesh removed off a Mesh-shaped collider"),
        ro!("collision_mesh", "the collision mesh a Mesh-shaped collider builds from instead of its entity's Mesh"),
    ];
    JointComponent => joint, joint_mut, &[
        op!("kind", joint::set_kind),
        op!("connected_body", joint::set_connected_body),
        op!("anchor", joint::set_anchor),
        op!("connected_anchor", joint::set_connected_anchor),
        op!("auto_configure_connected_anchor", joint::set_auto_configure_connected_anchor),
        op!("axis", joint::set_axis),
        op!("swing_axis", joint::set_swing_axis),
        op!("use_limits", joint::set_use_limits),
        with!("limits", |j, v: Vec2| joint::set_limits(j, v.x, v.y)),
        op!("swing_limit", joint::set_swing_limit),
        op!("swing2_limit", joint::set_swing2_limit),
        op!("break_force", joint::set_break_force),
        op!("break_torque", joint::set_break_torque),
        op!("enable_collision", joint::set_enable_collision),
        op!("drive_strength", joint::set_drive_strength),
        op!("drive_damping", joint::set_drive_damping),
    ];
    BreakableComponent => breakable, breakable_mut, &[
        op!("damage_threshold", breakable::set_damage_threshold),
        op!("impact_threshold", breakable::set_impact_threshold),
        op!("impulse", breakable::set_impulse),
        op!("lifetime", breakable::set_lifetime),
        ro!("broken", "set by the break (Breakable.Break)"),
        ro!("loose", "a loose piece's age in ticks, counted by the physics step"),
    ];
    CharacterControllerComponent => character_controller, character_controller_mut, &[
        op!("height", cc::set_height),
        op!("radius", cc::set_radius),
        op!("center", cc::set_center),
        op!("step_offset", cc::set_step_offset),
        op!("slope_limit", cc::set_slope_limit),
        op!("skin_width", cc::set_skin_width),
        op!("min_move_distance", cc::set_min_move_distance),
    ];
}
