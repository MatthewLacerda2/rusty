//! A `Gpu` and a `Cpu` emitter of one seed, tick for tick.

use glam::{Quat, Vec3};

use super::{boxes, rig, DT};
use crate::passes::particles::gpu::record::{bake_lut, packed_axis};
use crate::passes::particles::gpu::twin::lut_at;
use rusty_components::particle::{EmitShape, EmitterFrame, ParticleSimulation, SimulationSpace};
use rusty_components::ParticleEmitterComponent;
use rusty_core::curve::{Curve, Range};

/// `particles::gpu::axis_of`.
fn axis_of(tumble: u32) -> Vec3 {
    let half = |v: u32| (f32::from(v as u16 as i16) / 32767.0).max(-1.0);
    let (x, y) = (half(tumble), half(tumble >> 16));
    let z = 1.0 - x.abs() - y.abs();
    let under = (-z).max(0.0);
    let fold = |v: f32| if v >= 0.0 { v - under } else { v + under };
    Vec3::new(fold(x), fold(y), z).normalize()
}

#[test]
fn a_packed_axis_is_within_a_hundredth_of_a_degree() {
    for i in 0..2000 {
        let (a, z) = (i as f32 * 2.4, (i as f32 / 999.5 - 1.0).clamp(-1.0, 1.0));
        let r = (1.0 - z * z).sqrt();
        let axis = Vec3::new(r * a.cos(), r * a.sin(), z);
        let off = axis.cross(axis_of(packed_axis(axis))).length();
        assert!(off < 0.01_f32.to_radians(), "{axis}: {off}");
    }
}

fn tumbling(simulation: ParticleSimulation, space: SimulationSpace) -> ParticleEmitterComponent {
    ParticleEmitterComponent {
        simulation_space: space,
        shape: EmitShape::Sphere { radius: 1.0 },
        speed: Range::new(0.5, 2.0),
        size: Range::new(0.2, 0.6),
        size_over_life: Curve::linear(1.0, 0.4),
        rotation: Range::new(0.0, 360.0),
        rotation_speed: Curve::constant(200.0),
        lifetime: Range::new(3.0, 5.0),
        gravity: Vec3::new(0.0, -2.0, 0.0),
        seed: 3148,
        ..boxes(simulation)
    }
}

#[test]
fn gpu_each_particle_stands_grows_and_tumbles_as_its_cpu_twin() {
    for space in [SimulationSpace::World, SimulationSpace::Local] {
        let Some(mut rig) = rig(tumbling(ParticleSimulation::Gpu, space)) else {
            return;
        };
        let from = EmitterFrame::new(Vec3::Y, Quat::from_rotation_z(0.4), Vec3::ONE);
        let to = EmitterFrame::new(Vec3::X, Quat::from_rotation_x(1.1), Vec3::splat(1.3));
        rig.emit(from, 40);
        let mut cpu = tumbling(ParticleSimulation::Cpu, space);
        cpu.emit_at(from, 40);
        rig.edit(|e| e.carry_to(to));
        cpu.carry_to(to);
        for _ in 0..90 {
            rig.tick();
            // As `app::systems::particles` does with no force, drag nor collision.
            for p in &mut cpu.runtime.particles {
                p.velocity += cpu.gravity * DT;
                p.rotation += 200_f32.to_radians() * DT;
                p.position += p.velocity * DT;
                p.age += DT;
            }
            rig.render();
        }
        let e = rig.edit(|e| e.clone());
        let (lut, turn, frame) = (bake_lut(&e), e.gpu_turn(), e.gpu_space());
        for (got, want) in rig.particles().iter().zip(&cpu.runtime.particles) {
            let at = frame.transform_point3(got.position.into());
            let size = got.size * lut_at(&lut, 0, got.age / got.lifetime).x;
            let turned = turn * Quat::from_axis_angle(axis_of(got.tumble), got.rotation);
            let angle = turned.angle_between(want.orientation());
            // Lavapipe: 4e-5 m, 2e-6 and 0.001 rad (an acos near 1).
            assert!((at - want.position).length() < 1e-3, "{space:?}: {at}");
            assert!((size - cpu.size_of(want)).abs() < 1e-4, "{space:?}: {size}");
            assert!(angle < 0.005, "{space:?}: {angle} rad");
        }
        assert_eq!(rig.args()[1], 40, "and every one is drawn");
    }
}
