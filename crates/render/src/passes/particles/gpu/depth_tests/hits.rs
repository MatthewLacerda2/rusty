//! What is hit, and what is not.

use glam::{Quat, Vec3};

use super::{block, falling, rig};
use crate::passes::particles::gpu::record::{bake_lut, GpuParticle};
use crate::passes::particles::gpu::twin::advance;
use rusty_components::particle::{ParticleSimulation, SimulationSpace};
use rusty_components::CollisionResponse::{Bounce, Die, None as Free};

const FROM: Vec3 = Vec3::new(0.0, 2.0, 0.0);

#[test]
fn gpu_a_particle_bounces_on_the_seen_floor_and_dies_on_it_with_die() {
    let Some(mut free) = rig(falling(Free, 0.8), FROM, Quat::IDENTITY) else {
        return;
    };
    assert!(free.run(60).0 < -1.0, "with no collision it falls through");
    let mut bounce = free.again(falling(Bounce, 0.8), FROM);
    let (low, up) = bounce.run(60);
    // Measured on lavapipe: low 0.001, up 5.5.
    assert!(low > -0.02 && low < 0.3, "it reaches the floor: {low}");
    assert!(up > 3.0, "and goes back up: {up}");
    let mut die = bounce.again(falling(Die, 0.8), FROM);
    die.run(60);
    assert!(!die.particle().0.alive(), "Die: it no longer draws");
    let e = die.scene.world.particles(die.id).expect("emitter");
    assert_eq!(e.live_count(), 1, "and counts until its lifetime ends");
}

#[test]
fn gpu_a_resting_particle_stays_on_the_floor() {
    let Some(mut rest) = rig(falling(Bounce, 0.0), FROM, Quat::IDENTITY) else {
        return;
    };
    let low = rest.run(200).0;
    let at = rest.particle().1;
    assert!(low > -0.02 && at.y.abs() < 0.05, "low {low}, at {}", at.y);
}

#[test]
fn gpu_a_particle_behind_a_wall_and_one_off_screen_fall_on() {
    let Some(mut free) = rig(falling(Free, 0.8), FROM, Quat::IDENTITY) else {
        return;
    };
    free.run(40);
    let want = free.particle().1.y;
    let fall_on = |mut r: super::Rig, name: &str| {
        let (_, up) = r.run(40);
        let at = r.particle().1.y;
        assert!(
            up < 0.0 && (at - want).abs() < 1e-4,
            "{name}: {at} vs {want}"
        );
        r
    };
    let mut hidden = free.again(falling(Bounce, 0.8), FROM);
    block(
        &mut hidden.scene,
        Vec3::new(0.0, 1.0, 2.0),
        Vec3::new(8.0, 6.0, 0.1),
    );
    let beside = Vec3::new(30.0, 2.0, 0.0);
    let off = fall_on(hidden, "behind a wall").again(falling(Bounce, 0.8), beside);
    fall_on(off, "off screen");
}

#[test]
fn gpu_a_turned_local_emitter_bounces_on_the_floor_it_is_drawn_over() {
    let mut e = falling(Bounce, 0.8);
    e.simulation_space = SimulationSpace::Local;
    let Some(mut r) = rig(e, FROM, Quat::IDENTITY) else {
        return;
    };
    let moved = rusty_components::particle::EmitterFrame::new(
        Vec3::new(1.0, 2.5, -1.0),
        Quat::from_rotation_z(0.6),
        Vec3::ONE,
    );
    (r.scene.world.particles_mut(r.id).expect("emitter")).carry_to(moved);
    r.run(1);
    let start = r.particle().1;
    let (low, up) = r.run(70);
    assert!(low > -0.02 && low < 0.3 && up > 2.0, "low {low}, up {up}");
    // It goes where the turn sends it, straight on through the bounce.
    let end = r.particle().1;
    let off = glam::Vec2::new(end.x - start.x, end.z - start.z);
    assert!(off.x > 0.5 && off.y.abs() < 0.05, "{off}");
}

#[test]
fn gpu_a_thickness_of_zero_hits_nothing() {
    let mut e = falling(Bounce, 0.8);
    e.depth_collision.thickness = 0.0;
    let Some(mut r) = rig(e, FROM, Quat::IDENTITY) else {
        return;
    };
    assert!(r.run(60).0 < -1.0, "it falls through");
}

#[test]
fn gpu_with_no_collision_no_depth_is_kept_and_the_step_is_the_old_one() {
    let Some(mut r) = rig(falling(Free, 0.8), FROM, Quat::IDENTITY) else {
        return;
    };
    r.run(40);
    assert!(r.view.particle_depth.is_none(), "no copy of the depth");
    let e = r.scene.world.particles(r.id).expect("emitter");
    let lut = bake_lut(&e);
    let gravity = Vec3::new(0.0, -9.8, 0.0);
    let birth = e.runtime.gpu.births().next().expect("one birth");
    let mut want = GpuParticle::born(birth);
    let dts = [[super::DT, 0.0]; 40];
    advance(&mut want, (40, 1), gravity, &lut, (&dts, 0.0), None);
    drop(e);
    let got = r.particle().0;
    let off = (Vec3::from(got.position) - Vec3::from(want.position)).length();
    assert!(off < 1e-4, "{got:?} vs {want:?}");
}

#[test]
fn gpu_a_switch_to_cpu_lets_the_kept_depth_go() {
    let Some(mut r) = rig(falling(Bounce, 0.8), FROM, Quat::IDENTITY) else {
        return;
    };
    r.run(2);
    assert!(r.view.particle_depth.is_some());
    let mut e = r.scene.world.particles_mut(r.id).expect("emitter");
    e.simulation = ParticleSimulation::Cpu;
    drop(e);
    r.render();
    assert!(r.view.particle_depth.is_none());
}
