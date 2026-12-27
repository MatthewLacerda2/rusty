use glam::Vec3;

use super::{camera, rig, still, Rig};
use crate::passes::particles::gpu::sort::Projection;
use rusty_components::particle::{EmitShape, ParticleBlend, ParticleSimulation};
use rusty_scene::Camera;

/// Every live slot once, and each no farther than the one drawn before it, to a key step.
fn holds(rig: &Rig, camera: &Camera, live: usize, what: &str) {
    let (count, order) = rig.drawn();
    let particles = rig.particles();
    assert_eq!(
        count as usize, live,
        "{what}: the live ones alone are drawn"
    );
    let mut slots = order.clone();
    slots.sort_unstable();
    slots.dedup();
    assert_eq!(slots.len(), live, "{what}: each once");
    let depth = |slot: &u32| {
        let p = particles[*slot as usize];
        assert!(p.alive(), "{what}: slot {slot} is empty");
        (Vec3::from(p.position) - camera.position).dot(camera.forward())
    };
    let depths: Vec<f32> = order.iter().map(depth).collect();
    // A key step of the logarithmic range is under 2 in 10,000 of the depth.
    let out = depths.windows(2).find(|w| w[1] > w[0] * 1.0004 + 1e-4);
    assert_eq!(out, None, "{what}: farthest first");
}

/// Enough for 20 tiles, so the counts span two scan blocks, and every digit of the key.
#[test]
fn gpu_the_live_slots_draw_farthest_first_for_each_of_two_facing_cameras() {
    let mut e = still(ParticleSimulation::Gpu);
    e.shape = EmitShape::Box {
        size: Vec3::new(4.0, 4.0, 12.0),
    };
    e.max_particles = 8000;
    let Some(mut rig) = rig(e) else {
        return;
    };
    rig.emit(Vec3::ZERO, [1.0; 4], 5000);
    let (front, back) = (camera(10.0), camera(-10.0));
    rig.render(&front);
    holds(&rig, &front, 5000, "front");
    let first = rig.drawn().1;
    rig.render(&back);
    holds(&rig, &back, 5000, "back");
    assert_ne!(first, rig.drawn().1, "each camera has its own order");
    rig.render(&front);
    assert_eq!(first, rig.drawn().1, "and the first its own again");
}

#[test]
fn gpu_an_orthographic_camera_sorts_by_depth_too() {
    let mut e = still(ParticleSimulation::Gpu);
    e.shape = EmitShape::Box {
        size: Vec3::new(2.0, 2.0, 8.0),
    };
    e.max_particles = 300;
    let Some(mut rig) = rig(e) else {
        return;
    };
    rig.emit(Vec3::ZERO, [1.0; 4], 300);
    let mut front = camera(10.0);
    front.projection = Projection::Orthographic { size: 4.0 };
    rig.render(&front);
    let (count, order) = rig.drawn();
    let particles = rig.particles();
    let z: Vec<f32> = order
        .iter()
        .map(|s| particles[*s as usize].position[2])
        .collect();
    assert_eq!(count, 300);
    // A linear key step of a 1000 m far plane is 1.5 cm.
    assert!(z.windows(2).all(|w| w[1] > w[0] - 0.02), "{z:?}");
}

#[test]
fn gpu_empty_slots_are_left_out_of_the_draw() {
    let mut e = still(ParticleSimulation::Gpu);
    e.max_particles = 100;
    e.lifetime = rusty_core::curve::Range::constant(0.001);
    let Some(mut rig) = rig(e) else {
        return;
    };
    // Dead within their first step, so their slots are empty again.
    rig.emit(Vec3::ZERO, [1.0; 4], 40);
    rig.edit(|e| e.lifetime = rusty_core::curve::Range::constant(1000.0));
    rig.emit(Vec3::ZERO, [1.0; 4], 7);
    let cam = camera(5.0);
    rig.render(&cam);
    let live = rig.particles().iter().filter(|p| p.alive()).count();
    assert!(live < 47, "some slots are empty: {live}");
    holds(&rig, &cam, live, "with empty slots");
}

#[test]
fn gpu_only_an_alpha_gpu_emitter_records_a_sort_or_holds_one() {
    let mut e = still(ParticleSimulation::Gpu);
    e.blend = ParticleBlend::Additive;
    let Some(mut rig) = rig(e) else {
        return;
    };
    rig.emit(Vec3::ZERO, [1.0; 4], 4);
    let cam = camera(5.0);
    rig.render(&cam);
    rig.render(&cam);
    let additive = rig.r.frame_counters.ops.compute_passes;
    assert!(!rig.sorted(), "additive sums in any order");
    rig.edit(|e| e.blend = ParticleBlend::Alpha);
    rig.render(&cam);
    assert!(rig.sorted());
    assert_eq!(rig.r.frame_counters.ops.compute_passes, additive + 1);
    // Culled from the camera: no pass, though the buffers stay.
    let mut blind = camera(5.0);
    blind.culling_mask = 0;
    rig.render(&blind);
    assert_eq!(rig.r.frame_counters.ops.compute_passes, additive);
    rig.edit(|e| e.blend = ParticleBlend::Additive);
    rig.render(&cam);
    assert!(!rig.sorted(), "a switch to additive lets them go");
}
