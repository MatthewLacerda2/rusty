use glam::Vec3;

use crate::PhysicsWorld;
use rusty_components::{ColliderComponent, ColliderShape, RigidBodyComponent};
use rusty_scene::skeleton::rig::armature_owner;
use rusty_scene::skeleton::{RagdollOptions, HITBOX_NAME};
use rusty_scene::Scene;

fn collider() -> ColliderComponent {
    let shape = ColliderShape::Box {
        size: Vec3::splat(0.2),
    };
    ColliderComponent {
        shape,
        ..rusty_scene::create::default_collider()
    }
}

fn crates(scene: &mut Scene, n: usize) {
    for i in 0..n {
        let id = scene.add_entity("Crate".to_string());
        let at = Vec3::new((i % 50) as f32, 2.0 + (i / 50) as f32, 0.0);
        scene.world.transform_mut(id).unwrap().position = at * 0.5;
        scene.world.set_collider(id, Some(collider()));
        let rb = RigidBodyComponent {
            is_kinematic: false,
            ..rusty_scene::create::defaults::default_rigidbody()
        };
        scene.world.set_rigidbody(id, Some(rb));
    }
}

fn ragdoll(scene: &mut Scene) -> u32 {
    let rig = armature_owner(scene);
    scene.sync_skeleton(rig);
    for name in ["hips", "spine", "head"] {
        let bone = scene.find_bone(rig, name).unwrap();
        let hb = scene.add_entity(HITBOX_NAME.to_string());
        scene.set_parent(hb, Some(bone)).unwrap();
        scene.world.set_collider(hb, Some(collider()));
    }
    scene
        .build_ragdoll(rig, &RagdollOptions::default())
        .unwrap();
    rig
}

/// What `pose_bones` walked before it kept its bones: every body, for the dynamic bones.
fn every_body(physics: &PhysicsWorld, scene: &Scene) -> Vec<(usize, u32)> {
    let dynamic = physics.plan.keys().filter(|id| {
        let body = physics
            .id_to_body
            .get(id)
            .and_then(|&h| physics.bodies.get(h));
        body.is_some_and(|b| b.is_dynamic())
    });
    let bones = dynamic.filter(|&&id| scene.is_bone(id));
    let mut out: Vec<(usize, u32)> = bones
        .map(|&id| (scene.world.ancestors(id).count(), id))
        .collect();
    out.sort_unstable();
    out
}

#[test]
fn one_ragdoll_among_a_thousand_bodies_poses_the_bones_a_walk_of_every_body_finds() {
    let mut scene = Scene::new();
    crates(&mut scene, 500);
    let rig = ragdoll(&mut scene);
    crates(&mut scene, 500);
    let mut physics = PhysicsWorld::from_scene(&scene);
    physics.step(&mut scene, 1.0 / 60.0);
    assert!(
        physics.posed_bones(&mut scene).is_empty(),
        "kinematic: none"
    );
    assert_eq!(every_body(&physics, &scene), vec![]);
    scene.set_ragdoll(rig, true, |_| None).unwrap();
    for _ in 0..3 {
        physics.step(&mut scene, 1.0 / 60.0);
        let posed = physics.posed_bones(&mut scene);
        assert_eq!(posed.len(), 3, "hips, spine and head");
        assert_eq!(posed, every_body(&physics, &scene));
        physics.pose_bones(&mut scene);
    }
    scene.destroy_entity(rig);
    physics.step(&mut scene, 1.0 / 60.0);
    assert!(
        physics.posed_bones(&mut scene).is_empty(),
        "gone with its rig"
    );
    assert_eq!(every_body(&physics, &scene), vec![]);
}
