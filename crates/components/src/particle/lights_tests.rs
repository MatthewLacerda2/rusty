use glam::{Quat, Vec3};

use super::*;
use crate::particle::{EmitterFrame, ParticleSimulation};
use rusty_core::random::Random;

fn emitter(ratio: f32, max_lights: u32) -> ParticleEmitterComponent {
    let lights = ParticleLights {
        enabled: true,
        ratio,
        max_lights,
        ..Default::default()
    };
    ParticleEmitterComponent {
        lights,
        max_particles: 1000,
        spread: 0.0,
        seed: 7,
        ..Default::default()
    }
}

fn emit(e: &mut ParticleEmitterComponent, count: u32) -> Vec<bool> {
    let frame = EmitterFrame::new(Vec3::ZERO, Quat::IDENTITY, Vec3::ONE);
    e.emit_at(frame, count);
    e.runtime.particles.iter().map(|p| p.light).collect()
}

#[test]
fn the_ratio_and_the_cap_hold_and_a_seed_picks_the_same_particles() {
    let picked = emit(&mut emitter(0.25, 256), 800);
    let share = picked.iter().filter(|&&l| l).count() as f32 / 800.0;
    assert!((0.2..0.3).contains(&share), "a quarter carry one: {share}");
    assert_eq!(picked, emit(&mut emitter(0.25, 256), 800), "the same seed");

    let mut capped = emitter(1.0, 8);
    let first = emit(&mut capped, 20);
    assert_eq!(first.iter().filter(|&&l| l).count(), 8);
    assert_eq!(capped.particle_lights().count(), 8);
    // A carrier that dies frees its place for a particle born later, never one already born.
    capped.runtime.particles.remove(0);
    let now = emit(&mut capped, 1);
    assert_eq!(now.iter().filter(|&&l| l).count(), 8);
    assert!(now[19] && !now[7..19].contains(&true), "{now:?}");

    capped.lights.max_lights = 3;
    assert_eq!(capped.particle_lights().count(), 3, "a lowered cap");
    assert_eq!(emit(&mut emitter(0.0, 8), 20), vec![false; 20]);
}

#[test]
fn with_the_module_off_a_birth_draws_nothing_from_the_stream() {
    let mut off = emitter(0.5, 8);
    off.lights.enabled = false;
    emit(&mut off, 10);
    assert_eq!(off.runtime.rng.value(), Random::new(7).value());
    assert_eq!(off.particle_lights().count(), 0);
}

#[test]
fn a_light_follows_its_particles_colour_alpha_and_size() {
    let mut e = emitter(1.0, 8);
    e.lights.intensity = 3.0;
    e.lights.range = 20.0;
    emit(&mut e, 1);
    let p = &mut e.runtime.particles[0];
    (p.color, p.size, p.position) = ([1.0, 0.5, 0.25, 0.5], 0.2, Vec3::X);
    let light = e.particle_lights().next().expect("it shines");
    assert_eq!(light.position, Vec3::X);
    assert_eq!(light.color, [1.0, 0.5, 0.25]);
    assert_eq!((light.intensity, light.range), (1.5, 4.0));

    for (color, size) in [
        ([1.0, 0.5, 0.25, 0.0], 0.2),
        ([0.0; 4], 0.2),
        ([1.0; 4], 0.0),
    ] {
        let p = &mut e.runtime.particles[0];
        (p.color, p.size) = (color, size);
        assert_eq!(e.particle_lights().count(), 0, "{color:?} {size}");
    }
}

#[test]
fn a_gpu_emitter_lights_nothing() {
    let mut e = emitter(1.0, 8);
    emit(&mut e, 4);
    e.simulation = ParticleSimulation::Gpu;
    assert_eq!(e.particle_lights().count(), 0);
}
