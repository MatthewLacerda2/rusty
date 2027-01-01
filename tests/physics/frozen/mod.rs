//! `Rigidbody.constraints`: a body's position and rotation frozen on the world's axes.

mod api;
mod contacts;
mod joints;
#[cfg(feature = "dev")]
mod lifecycle;
mod motion;
mod replay;

use glam::{BVec3, Vec3};
use rusty::components::{ColliderComponent, ColliderShape, RigidBodyComponent};
use rusty::edit::authoring::{default_collider, default_rigidbody};
use rusty::physics::PhysicsWorld;
use rusty::scene::Scene;

const DT: f32 = 1.0 / 60.0;
const NONE: BVec3 = BVec3::FALSE;
const ALL: BVec3 = BVec3::TRUE;
const Y: BVec3 = BVec3::new(false, true, false);

/// A dynamic box frozen on the axes given.
fn add_body(scene: &mut Scene, at: Vec3, size: Vec3, (position, rotation): (BVec3, BVec3)) -> u32 {
    let id = scene.add_entity("Body".to_string());
    scene.world.transform_mut(id).unwrap().position = at;
    let collider = ColliderComponent {
        shape: ColliderShape::Box { size },
        ..default_collider()
    };
    scene.world.set_collider(id, Some(collider));
    let rb = RigidBodyComponent {
        freeze_position: position,
        freeze_rotation: rotation,
        ..default_rigidbody()
    };
    scene.world.set_rigidbody(id, Some(rb));
    id
}

fn add_floor(scene: &mut Scene) -> u32 {
    let size = Vec3::new(40.0, 1.0, 40.0);
    let id = add_body(scene, Vec3::new(0.0, -0.5, 0.0), size, (NONE, NONE));
    scene.world.set_rigidbody(id, None);
    scene.world.set_static(id, true);
    id
}

fn run(physics: &mut PhysicsWorld, scene: &mut Scene, ticks: usize) {
    for _ in 0..ticks {
        physics.step(scene, DT);
    }
}

fn at(scene: &Scene, id: u32) -> Vec3 {
    scene.world.transform(id).unwrap().position
}

fn velocity(scene: &Scene, id: u32) -> (Vec3, Vec3) {
    let rb = scene.world.rigidbody(id).unwrap();
    (rb.velocity, rb.angular_velocity)
}
