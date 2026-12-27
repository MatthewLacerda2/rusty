//! `cs_step` on a real adapter against its CPU twin, with each force on.

use glam::{Quat, Vec3};

use super::record::{bake_lut, GpuParticle};
use super::twin::advance;
use crate::Renderer;
use rusty_components::particle::{
    EmitShape, EmitterFrame, ParticleEmitterComponent, ParticleForces, ParticleSimulation,
    SimulationSpace,
};
use rusty_core::curve::{Curve, Range};
use rusty_scene::Scene;

/// Positions and velocities after 90 steps agree this closely (measured on lavapipe).
const TOLERANCE: f32 = 1e-3;
const STEPS: u32 = 90;
const DT: f32 = 1.0 / 60.0;

pub(super) fn read<T: bytemuck::Pod>(r: &Renderer, buffer: &wgpu::Buffer) -> Vec<T> {
    let staging = r.device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: buffer.size(),
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut encoder = r.device.create_command_encoder(&Default::default());
    encoder.copy_buffer_to_buffer(buffer, 0, &staging, 0, buffer.size());
    r.queue.submit([encoder.finish()]);
    staging.slice(..).map_async(wgpu::MapMode::Read, |_| {});
    let _ = r.device.poll(wgpu::PollType::wait_indefinitely());
    let mapped = staging.slice(..).get_mapped_range().expect("mapped");
    bytemuck::cast_slice(&mapped).to_vec()
}

fn emitter(forces: &ParticleForces, space: SimulationSpace) -> ParticleEmitterComponent {
    ParticleEmitterComponent {
        simulation: ParticleSimulation::Gpu,
        simulation_space: space,
        forces: forces.clone(),
        shape: EmitShape::Sphere { radius: 2.0 },
        lifetime: Range::constant(5.0),
        speed: Range::new(0.5, 2.0),
        gravity: Vec3::new(0.0, -1.0, 0.0),
        drag: Curve::constant(0.2),
        max_particles: 64,
        ..Default::default()
    }
}

/// 64 particles born under a turned frame, the sim `STEPS` ticks on.
fn stepped(name: &str, forces: &ParticleForces, space: SimulationSpace) -> (Scene, u32) {
    let mut scene = Scene::new();
    let id = scene.add_entity(name.to_string());
    scene.world.set_particles(id, Some(emitter(forces, space)));
    let frame = EmitterFrame::new(
        Vec3::new(1.0, 2.0, 3.0),
        Quat::from_rotation_x(0.4),
        Vec3::ONE,
    );
    {
        let mut e = scene.world.particles_mut(id).expect("emitter");
        e.emit_at(frame, 64);
        for _ in 0..STEPS {
            e.runtime.gpu.step(DT);
        }
    }
    (scene, id)
}

fn check(r: &mut Renderer, name: &str, forces: &ParticleForces, space: SimulationSpace) {
    let (scene, id) = stepped(name, forces, space);
    r.step_gpu_particles(&scene, None, None);
    let got: Vec<GpuParticle> = read(
        r,
        &r.particle_renderer.gpu.emitters[&(scene.id(), id)].particles,
    );
    let uniform = r.particle_renderer.gpu.emitters[&(scene.id(), id)].emitter;
    let e = scene.world.particles(id).expect("emitter");
    let field = e.force_field();
    assert!(field.is_some(), "{name}: the force is on");
    let gravity = Vec3::from_slice(&uniform.gravity[..3]);
    let lut = bake_lut(&e);
    let dts: Vec<[f32; 2]> = (1..=u64::from(STEPS))
        .map(|s| [DT, e.runtime.gpu.time_at(s - 1).unwrap_or(0.0) as f32])
        .collect();
    let mut far = 0.0f32;
    for birth in e.runtime.gpu.births() {
        let mut want = GpuParticle::born(birth);
        let mut unforced = want;
        advance(
            &mut want,
            (STEPS, 1),
            gravity,
            &lut,
            (&dts, 0.0),
            field.as_ref(),
        );
        advance(&mut unforced, (STEPS, 1), gravity, &lut, (&dts, 0.0), None);
        let at = got[birth.slot as usize];
        for (a, b) in [(at.position, want.position), (at.velocity, want.velocity)] {
            let off = (Vec3::from(a) - Vec3::from(b)).length();
            assert!(off < TOLERANCE, "{name} {space:?}: {a:?} vs {b:?}");
        }
        far = far.max((Vec3::from(want.position) - Vec3::from(unforced.position)).length());
    }
    assert!(
        far > 0.05,
        "{name}: the force moved particles by only {far}"
    );
}

#[test]
fn gpu_the_step_shader_matches_its_twin_with_each_force() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(8, 8) else {
        return;
    };
    let mut noise = ParticleForces::default();
    noise.noise.strength = 3.0;
    noise.noise.frequency = 0.7;
    noise.noise.scroll_speed = 0.5;
    noise.noise.octaves = 3;
    let mut force = ParticleForces::default();
    force.force.acceleration = Vec3::new(2.0, 1.0, -1.0);
    force.force.over_life = Curve::linear(1.0, 0.0);
    let mut vortex = ParticleForces::default();
    vortex.vortex.strength = 4.0;
    vortex.vortex.pull = 1.0;
    let mut attract = ParticleForces::default();
    attract.attract.strength = 6.0;
    attract.attract.point = Vec3::new(0.0, 1.0, 0.0);
    let all = ParticleForces {
        noise: noise.noise,
        force: force.force.clone(),
        vortex: vortex.vortex,
        attract: attract.attract,
    };
    let cases = [
        ("noise", &noise),
        ("force", &force),
        ("vortex", &vortex),
        ("attract", &attract),
        ("all", &all),
    ];
    for space in [SimulationSpace::World, SimulationSpace::Local] {
        for (name, forces) in cases {
            check(&mut r, name, forces, space);
        }
    }
}
