use glam::{Quat, Vec3};

use super::*;
use crate::particle::{EmitterFrame, SimulationSpace};

fn field(forces: &ParticleForces, space: SimulationSpace, home: EmitterFrame) -> ForceField {
    ForceField::new(forces, space, home, Vec3::ZERO).expect("a force is on")
}

fn world(forces: &ParticleForces) -> ForceField {
    field(forces, SimulationSpace::World, EmitterFrame::IDENTITY)
}

fn near(a: Vec3, b: Vec3) {
    assert!((a - b).length() < 1e-5, "{a} vs {b}");
}

#[test]
fn no_force_is_no_field() {
    let off = |f: ParticleForces| {
        let home = EmitterFrame::IDENTITY;
        ForceField::new(&f, SimulationSpace::World, home, Vec3::ZERO)
    };
    assert_eq!(off(ParticleForces::default()), None);
    let mut inert = ParticleForces::default();
    inert.noise.frequency = 9.0;
    inert.noise.strength = f32::NAN;
    inert.force.acceleration = Vec3::INFINITY;
    inert.vortex.strength = 3.0;
    inert.vortex.axis = Vec3::ZERO;
    inert.attract.strength = 3.0;
    inert.attract.radius = 0.0;
    assert_eq!(off(inert), None);
}

#[test]
fn the_force_is_in_the_emitters_space_and_follows_its_curve() {
    let mut f = ParticleForces::default();
    f.force.acceleration = Vec3::new(2.0, 0.0, 0.0);
    near(world(&f).acceleration(Vec3::ONE, 0.5, 0.0), Vec3::X);
    let turned = EmitterFrame::new(
        Vec3::ZERO,
        Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
        Vec3::ONE,
    );
    let a = field(&f, SimulationSpace::World, turned).acceleration(Vec3::ZERO, 1.0, 0.0);
    near(a, Vec3::new(0.0, 0.0, -2.0));
}

#[test]
fn a_vortex_turns_about_its_axis_and_pulls_toward_it() {
    let mut f = ParticleForces::default();
    f.vortex.strength = 3.0;
    f.vortex.pull = 2.0;
    let at = EmitterFrame::new(Vec3::new(1.0, 0.0, 0.0), Quat::IDENTITY, Vec3::ONE);
    let field = field(&f, SimulationSpace::World, at);
    // Two units out along +x, at any height: right-handed about +y is -z, the pull -x.
    near(
        field.acceleration(Vec3::new(3.0, 7.0, 0.0), 1.0, 0.0),
        Vec3::new(-2.0, 0.0, -3.0),
    );
    near(
        field.acceleration(Vec3::new(1.0, 4.0, 0.0), 1.0, 0.0),
        Vec3::ZERO,
    );
}

#[test]
fn attraction_fades_to_nothing_at_its_radius() {
    let mut f = ParticleForces::default();
    f.attract.strength = 8.0;
    f.attract.radius = 4.0;
    f.attract.point = Vec3::new(0.0, 2.0, 0.0);
    let field = world(&f);
    near(
        field.acceleration(Vec3::new(0.0, 1.0, 0.0), 1.0, 0.0),
        Vec3::Y * 6.0,
    );
    near(
        field.acceleration(Vec3::new(0.0, 6.0, 0.0), 1.0, 0.0),
        Vec3::ZERO,
    );
    near(
        field.acceleration(Vec3::new(0.0, -9.0, 0.0), 1.0, 0.0),
        Vec3::ZERO,
    );
    near(field.acceleration(f.attract.point, 1.0, 0.0), Vec3::ZERO);
}

fn noisy(octaves: u32) -> ParticleForces {
    let mut f = ParticleForces::default();
    f.noise.strength = 1.0;
    f.noise.octaves = octaves;
    f
}

#[test]
fn noise_swirls_without_gathering() {
    let field = world(&noisy(3));
    let at = |p: Vec3| field.acceleration(p, 1.0, 0.0);
    let h = 1.0 / 256.0;
    let mut biggest = 0.0f32;
    for i in 0..50 {
        // Off the lattice planes, where the second derivative is continuous but steep.
        let p = Vec3::new(0.137, 0.331, 0.619) * i as f32 + Vec3::splat(0.05);
        let d = |e: Vec3| (at(p + e * h) - at(p - e * h)) / (2.0 * h);
        let divergence = d(Vec3::X).x + d(Vec3::Y).y + d(Vec3::Z).z;
        assert!(divergence.abs() < 0.2, "divergence {divergence} at {p}");
        biggest = biggest.max(at(p).length());
    }
    assert!(biggest > 0.5, "the field moves particles: {biggest}");
}

#[test]
fn noise_strength_octaves_frequency_and_scroll_do_what_they_say() {
    let p = Vec3::new(0.3, 1.7, -2.2);
    let base = world(&noisy(1)).acceleration(p, 1.0, 0.0);
    let mut f = noisy(1);
    f.noise.strength = 2.0;
    near(world(&f).acceleration(p, 1.0, 0.0), base * 2.0);
    assert_ne!(world(&noisy(2)).acceleration(p, 1.0, 0.0), base);
    assert_eq!(
        world(&noisy(99)).acceleration(p, 1.0, 0.0),
        world(&noisy(3)).acceleration(p, 1.0, 0.0)
    );
    let mut f = noisy(1);
    f.noise.frequency = 2.0;
    near(world(&f).acceleration(p / 2.0, 1.0, 0.0), base);
    let mut f = noisy(1);
    f.noise.scroll_speed = 0.5;
    near(world(&f).acceleration(p - Vec3::ONE, 1.0, 2.0), base);
}

#[test]
fn a_local_emitters_noise_moves_with_it() {
    let p = Vec3::new(0.3, 1.7, -2.2);
    let base = world(&noisy(2)).acceleration(p, 1.0, 0.0);
    let turn = Quat::from_rotation_z(0.7);
    let home = EmitterFrame::new(Vec3::new(5.0, -1.0, 2.0), turn, Vec3::ONE);
    let moved = field(&noisy(2), SimulationSpace::Local, home);
    near(
        moved.acceleration(home.matrix.transform_point3(p), 1.0, 0.0),
        turn * base,
    );
    let world_space = field(&noisy(2), SimulationSpace::World, home);
    near(world_space.acceleration(p, 1.0, 0.0), base);
}

#[test]
fn far_out_and_broken_positions_read_no_noise() {
    let field = world(&noisy(3));
    for p in [Vec3::splat(3e9), Vec3::splat(f32::INFINITY), Vec3::NAN] {
        assert_eq!(field.acceleration(p, 1.0, 0.0), Vec3::ZERO, "{p}");
    }
}

#[test]
fn noise_pushes_a_particle_at_a_lattice_corner() {
    for octaves in [1, 3] {
        let field = world(&noisy(octaves));
        for p in [Vec3::ZERO, Vec3::new(3.0, -2.0, 7.0)] {
            let a = field.acceleration(p, 1.0, 0.0);
            assert!(a.length() > 0.05, "{a} at {p}, {octaves} octaves");
        }
    }
}
