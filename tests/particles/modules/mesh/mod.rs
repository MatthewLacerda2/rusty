//! The *Mesh* shape through the real play loop: births follow a moved, a
//! posed and a lost target, survive a save and a prefab, and repeat for a seed.

use glam::Vec3;
use rusty::components::mesh::Vertex;
use rusty::components::particle::{EmitShape, ParticleEmitterComponent};
use rusty::core::curve::Range;
use rusty::scene::skeleton::rig;
use rusty::scene::{MeshComponent, Scene};

mod kept;
mod saved;

/// One triangle in the XY plane, facing +Z, every corner weighted to joint `joint`.
fn triangle(joint: u32) -> (Vec<Vertex>, Vec<u32>) {
    let vertices = [Vec3::ZERO, Vec3::X, Vec3::Y].map(|p| {
        let mut v = Vertex::new(p, Vec3::Z, [0.0; 2]);
        v.joint_indices = [joint, 0, 0, 0];
        v
    });
    (vertices.to_vec(), vec![0, 1, 2])
}

fn emitter(target: Option<u32>) -> ParticleEmitterComponent {
    ParticleEmitterComponent {
        rate: 0.0,
        speed: Range::constant(1.0),
        spread: 0.0,
        lifetime: Range::constant(100.0),
        max_particles: 4096,
        shape: EmitShape::Mesh {
            target,
            external: target.is_some(),
        },
        ..Default::default()
    }
}

/// A scene with a triangle named `Skull` and an emitter naming it.
pub(super) fn scene() -> (Scene, u32, u32) {
    let mut scene = Scene::new();
    let target = scene.add_entity("Skull".to_string());
    let (vertices, indices) = triangle(0);
    let mesh = MeshComponent::new("Asset", vertices, indices);
    scene.world.set_mesh(target, Some(mesh));
    let id = scene.add_entity("Flames".to_string());
    scene.world.set_particles(id, Some(emitter(Some(target))));
    (scene, id, target)
}

/// Where `n` more births land.
pub(super) fn emit(scene: &mut Scene, id: u32, n: u32) -> Vec<Vec3> {
    let before = scene.world.particles(id).unwrap().live_count();
    scene.emit_particles(id, n);
    let e = scene.world.particles(id).unwrap();
    let new = e.runtime.particles[before..].iter();
    new.map(|p| p.position).collect()
}

#[test]
fn births_follow_the_moved_target_and_repeat_for_a_seed() {
    let run = |x: f32| {
        let (mut scene, id, target) = scene();
        scene.world.transform_mut(target).unwrap().position.x = x;
        emit(&mut scene, id, 32)
    };
    let still = run(0.0);
    assert_eq!(still, run(0.0), "the same seed, the same births");
    for (a, b) in still.iter().zip(run(5.0)) {
        assert!((b - *a - Vec3::X * 5.0).length() < 1e-5, "{a} {b}");
        assert!(a.z == 0.0 && a.x + a.y <= 1.0 + 1e-6, "on the face: {a}");
    }
}

#[test]
fn births_on_a_skinned_mesh_follow_the_bone_in_the_tick_it_moves() {
    let run = |lift: f32| {
        let mut scene = Scene::new();
        let id = rig::armature_owner(&mut scene);
        let (vertices, indices) = triangle(2);
        let mut mesh = scene.world.mesh_mut(id).unwrap();
        mesh.vertices = vertices.into();
        mesh.indices = indices.into();
        drop(mesh);
        scene.sync_skeleton(id);
        scene.world.set_particles(id, Some(emitter(None)));
        let head = scene.find_bone(id, "head").unwrap();
        let from = scene.world.world_position(head);
        scene.world.transform_mut(head).unwrap().position.x += lift;
        let moved = scene.world.world_position(head) - from;
        (emit(&mut scene, id, 16), moved)
    };
    let (bind, _) = run(0.0);
    let (posed, moved) = run(2.0);
    assert!(moved.length() > 0.5, "{moved}");
    for (a, b) in bind.iter().zip(posed) {
        assert!((b - *a - moved).length() < 1e-5, "{a} {b} {moved}");
    }
}

#[test]
fn a_target_that_is_hidden_destroyed_or_stripped_stops_the_births() {
    let (mut scene, id, target) = scene();
    assert_eq!(emit(&mut scene, id, 4).len(), 4);
    scene.world.set_active(target, false);
    assert_eq!(emit(&mut scene, id, 4), []);
    scene.world.set_active(target, true);
    scene.world.set_mesh(target, None);
    assert_eq!(emit(&mut scene, id, 4), []);
    scene.world.despawn(target);
    assert_eq!(emit(&mut scene, id, 4), []);
}

#[test]
fn an_emitter_with_no_mesh_of_its_own_emits_from_the_point() {
    let mut scene = Scene::new();
    let id = scene.add_entity("Bare".to_string());
    scene.world.set_particles(id, Some(emitter(None)));
    scene.world.transform_mut(id).unwrap().position = Vec3::ONE;
    assert_eq!(emit(&mut scene, id, 3), [Vec3::ONE; 3]);
}

#[test]
fn the_play_loop_births_on_the_surface_every_tick_the_same_each_run() {
    let run = || {
        let (mut scene, id, _) = scene();
        scene.world.particles_mut(id).unwrap().rate = 600.0;
        let world = super::play(scene, 30);
        let w = world.borrow();
        let scene = w.scene().borrow();
        let e = scene.world.particles(id).unwrap();
        let live = e.runtime.particles.iter();
        live.map(|p| p.position).collect::<Vec<_>>()
    };
    let first = run();
    assert!(
        first.len() > 200 && first.iter().all(|p| p.z > 0.0),
        "launched along +Z"
    );
    assert_eq!(first, run());
}
