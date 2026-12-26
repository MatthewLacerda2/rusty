//! A `Gpu` particle dropped on a floor lands, bounces and dies where its `Cpu` twin does,
//! the one colliding with what the camera sees, the other with the physics world.

use std::cell::RefCell;
use std::rc::Rc;

use glam::Vec3;
use rusty::app::GameWorld;
use rusty::components::particle::{CollisionResponse, ParticleSimulation};
use rusty::components::MeshComponent;
use rusty::core::curve::Range;
use rusty::dev::capture::CaptureHost;
use rusty::dev::screenshot::capture_into;
use rusty::scene::{Camera, ColliderComponent, ColliderShape, Scene};

use super::{centroid, emit, emitter};
use crate::gpu::fog::scene::wall_scene;
use crate::gpu::particle::scene::{is_red, white_sprite};

const SIDE: u32 = 128;

fn floored(simulation: ParticleSimulation, response: CollisionResponse) -> (GameWorld, u32) {
    let mut scene = wall_scene(40.0, [0.0; 3]);
    let floor = scene.add_entity("Floor".to_string());
    let size = Vec3::new(8.0, 1.0, 8.0);
    let (vertices, indices) =
        rusty::components::mesh::primitives::generate_box(size.x, size.y, size.z);
    scene.world.set_static(floor, true);
    scene.world.transform_mut(floor).unwrap().position = Vec3::new(0.0, -0.5, 0.0);
    let mesh = MeshComponent::new("Floor", vertices, indices);
    scene.world.set_mesh(floor, Some(mesh));
    scene.world.set_collider(
        floor,
        Some(ColliderComponent {
            shape: ColliderShape::Box { size },
            ..rusty::edit::authoring::default_collider()
        }),
    );
    let id = scene.add_entity("Drop".to_string());
    scene.world.transform_mut(id).unwrap().position = Vec3::new(0.0, 2.0, 0.0);
    let mut e = emitter(simulation);
    e.texture = Some(white_sprite().into());
    e.collision = response;
    e.bounciness = 0.8;
    e.size = Range::constant(0.3);
    e.speed = Range::constant(3.0);
    e.direction = Vec3::NEG_Y;
    e.gravity = Vec3::new(0.0, -9.8, 0.0);
    scene.world.set_particles(id, Some(e));
    let mut game = crate::play::playing(Rc::new(RefCell::new(scene)), 20.0);
    crate::play::run(&mut game, 1);
    (game, id)
}

/// The particle's height on screen (pixel row, down) at each of 60 ticks, a frame a tick;
/// `None` where nothing red is drawn. `None` outside with no adapter.
fn rows(simulation: ParticleSimulation, response: CollisionResponse) -> Option<Vec<Option<f32>>> {
    let mut host = CaptureHost::new();
    let camera = Camera::new(Vec3::new(0.0, 3.0, 6.0), -90.0, -20.0);
    let (mut game, id) = floored(simulation, response);
    let path = crate::temp::dir().join(format!("rusty_drop_{simulation:?}_{response:?}.png"));
    let mut shoot = |scene: &Scene| {
        let drew = capture_into(&mut host, scene, &camera, &path, SIDE, SIDE).expect("capture");
        drew.then(|| image::open(&path).expect("png").to_rgb8())
    };
    shoot(&game.scene().borrow())?; // a depth to collide with
    emit(&game, id, 1);
    let mut out = Vec::new();
    for _ in 0..60 {
        crate::play::run(&mut game, 1);
        let image = shoot(&game.scene().borrow())?;
        let red: Vec<bool> = image.pixels().map(|p| is_red(p.0)).collect();
        // `centroid` reads rows of 64.
        let row = centroid(&red).map(|(_, y)| y * 64.0 / SIDE as f32);
        out.push(row);
    }
    Some(out)
}

/// Rows (of 64) apart the twins may be; lavapipe measures 0 for both responses.
const TOLERANCE: f32 = 3.0;

#[test]
fn a_gpu_drop_bounces_where_its_cpu_twin_does_and_dies_where_it_does() {
    use CollisionResponse::{Bounce, Die, None as Free};
    let Some(cpu) = rows(ParticleSimulation::Cpu, Bounce) else {
        return;
    };
    let gpu = rows(ParticleSimulation::Gpu, Bounce).expect("adapter");
    let free = rows(ParticleSimulation::Gpu, Free).expect("adapter");
    let apart = |a: &[Option<f32>], b: &[Option<f32>]| {
        let both = a.iter().zip(b).filter_map(|(a, b)| Some((*a)? - (*b)?));
        both.fold(0.0f32, |m, d| m.max(d.abs()))
    };
    let seen = |a: &[Option<f32>]| a.iter().filter(|r| r.is_some()).count();
    assert!(seen(&gpu) >= 50, "the bouncing drop stays in view");
    assert!(apart(&cpu, &gpu) < TOLERANCE, "{cpu:?}\n{gpu:?}");
    assert!(seen(&free) < 40, "with no collision it is under the floor");
    let cpu = rows(ParticleSimulation::Cpu, Die).expect("adapter");
    let gpu = rows(ParticleSimulation::Gpu, Die).expect("adapter");
    assert!(seen(&cpu).abs_diff(seen(&gpu)) <= 1, "{cpu:?}\n{gpu:?}");
    assert!(seen(&gpu) > 5 && apart(&cpu, &gpu) < TOLERANCE);
}
