use glam::{Quat, Vec3};

use crate::PhysicsWorld;
use rusty_components::mesh::{MeshComponent, Vertex};
use rusty_components::{ColliderComponent, ColliderShape, RigidBodyComponent};
use rusty_scene::create::{
    create_entity, default_collider, defaults::default_rigidbody, Primitive,
};
use rusty_scene::Scene;

pub(super) const DT: f32 = 1.0 / 60.0;

/// The 2 m crate floor matters: rapier recycles a pair's contacts while its relative pose
/// drifts less than a window scaled by the pair's size; a 600 m floor makes that window tiny.
#[derive(Clone, Copy, Debug)]
pub(super) enum Floor {
    Box,
    Crate,
    Plane,
}

pub(super) fn floor(scene: &mut Scene, kind: Floor) {
    let id = match kind {
        Floor::Box | Floor::Crate => {
            let id = scene.add_entity("Floor".to_string());
            let across = if matches!(kind, Floor::Box) {
                600.0
            } else {
                2.0
            };
            let size = Vec3::new(across, 1.0, across);
            let collider = ColliderComponent {
                shape: ColliderShape::Box { size },
                ..default_collider()
            };
            scene.world.set_collider(id, Some(collider));
            scene.world.transform_mut(id).unwrap().position = Vec3::new(0.0, -0.5, 0.0);
            id
        }
        Floor::Plane => {
            let id = create_entity(scene, "Floor", Some(Primitive::Plane));
            // The primitive is 15 m square.
            scene.world.transform_mut(id).unwrap().scale = Vec3::new(40.0, 1.0, 40.0);
            id
        }
    };
    scene.world.set_static(id, true);
}

pub(super) fn body(
    scene: &mut Scene,
    shape: ColliderShape,
    rot: Quat,
    pos: Vec3,
    vel: Vec3,
    spin: Vec3,
) -> u32 {
    let id = scene.add_entity("Body".to_string());
    {
        let mut t = scene.world.transform_mut(id).unwrap();
        (t.position, t.rotation) = (pos, rot);
    }
    let collider = ColliderComponent {
        shape,
        ..default_collider()
    };
    scene.world.set_collider(id, Some(collider));
    let rb = RigidBodyComponent {
        velocity: vel,
        angular_velocity: spin,
        ..default_rigidbody()
    };
    scene.world.set_rigidbody(id, Some(rb));
    id
}

pub(super) fn floor_speed(scene: &Scene, id: u32) -> f32 {
    let v = scene.world.rigidbody(id).unwrap().velocity;
    Vec3::new(v.x, 0.0, v.z).length()
}

pub(super) fn run(scene: &mut Scene, seconds: f32, mut each: impl FnMut(&Scene)) {
    let mut world = PhysicsWorld::from_scene(scene);
    for _ in 0..(seconds / DT).round() as usize {
        world.step(scene, DT);
        each(scene);
    }
}

/// A dynamic upright prism with a convex `Mesh` collider: `sides`, its radius and its height, the
/// corners in the order `games/topple`'s `vase.glb` holds them.
pub(super) fn prism(
    scene: &mut Scene,
    (sides, radius, height): (usize, f32, f32),
    pos: Vec3,
    rot: Quat,
) -> u32 {
    let corner = |i: usize, y| {
        let angle = std::f32::consts::TAU * i as f32 / sides as f32;
        Vec3::new(radius * angle.cos(), y, -radius * angle.sin())
    };
    let half = Vec3::new(radius, height / 2.0, radius);
    let vertices: Vec<Vertex> = (0..sides)
        .flat_map(|i| [corner(i, -half.y), corner(i, half.y)])
        .map(|at| Vertex::new(at, Vec3::Y, [0.0, 0.0]))
        .collect();
    let shape = ColliderShape::Mesh {
        convex: true,
        local_min: -half,
        local_max: half,
    };
    let id = body(scene, shape, rot, pos, Vec3::ZERO, Vec3::ZERO);
    let indices: Vec<u32> = (0..vertices.len() as u32).collect();
    let mesh = MeshComponent::new("Prism", vertices, indices);
    scene.world.set_mesh(id, Some(mesh));
    id
}
