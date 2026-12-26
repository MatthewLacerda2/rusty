//! The *Forces* module through the real play loop: each force moves a particle as its formula
//! says, a run repeats bit for bit, an emitter with none is unchanged, and Lua writes them.

use std::cell::RefCell;
use std::rc::Rc;

use glam::Vec3;
use mlua::Lua;
use rusty::components::particle::{ParticleEmitterComponent, ParticleForces};
use rusty::core::curve::{Curve, Range};
use rusty::scene::Scene;
use rusty::script::api::bind;

const DT: f32 = 1.0 / 60.0;

fn emitter(forces: ParticleForces) -> ParticleEmitterComponent {
    ParticleEmitterComponent {
        rate: 0.0,
        speed: Range::constant(0.0),
        spread: 0.0,
        lifetime: Range::constant(100.0),
        forces,
        ..Default::default()
    }
}

/// One particle born at the origin, after `ticks` of play: its position and velocity.
fn run(e: ParticleEmitterComponent, ticks: usize) -> Vec<(Vec3, Vec3)> {
    let mut scene = Scene::new();
    let id = scene.add_entity("Smoke".to_string());
    scene.world.set_particles(id, Some(e));
    let scene = Rc::new(RefCell::new(scene));
    let mut game = crate::play::playing(scene.clone(), 20.0);
    {
        let mut scene = scene.borrow_mut();
        let frame = scene.world.emitter_frame(id);
        scene.world.particles_mut(id).unwrap().emit_at(frame, 3);
    }
    crate::play::run(&mut game, ticks);
    let scene = scene.borrow();
    let e = scene.world.particles(id).unwrap();
    let particles = e.runtime.particles.iter();
    particles.map(|p| (p.position, p.velocity)).collect()
}

#[test]
fn a_force_over_life_accelerates_as_its_curve_says() {
    let mut f = ParticleForces::default();
    f.force.acceleration = Vec3::X * 6.0;
    f.force.over_life = Curve::constant(0.5);
    let (position, velocity) = run(emitter(f), 30)[0];
    let n = 30.0;
    assert!((velocity.x - 3.0 * DT * n).abs() < 1e-4, "{velocity}");
    let want = 3.0 * DT * DT * n * (n + 1.0) / 2.0;
    assert!((position.x - want).abs() < 1e-4, "{position} vs {want}");
}

#[test]
fn attraction_and_vortex_move_a_particle_the_way_they_point() {
    let mut f = ParticleForces::default();
    f.attract.strength = 5.0;
    f.attract.point = Vec3::X * 2.0;
    let (position, _) = run(emitter(f), 10)[0];
    assert!(position.x > 0.01 && position.y == 0.0, "{position}");
    let mut f = ParticleForces::default();
    f.vortex.strength = 5.0;
    let mut e = emitter(f);
    e.shape = rusty::components::particle::EmitShape::Circle { radius: 2.0 };
    for (position, velocity) in run(e, 10) {
        let turning = position.cross(velocity);
        assert!(
            turning.y > 0.0,
            "right-handed about +y: {position} {velocity}"
        );
    }
}

fn noisy() -> ParticleForces {
    let mut f = ParticleForces::default();
    f.noise.strength = 4.0;
    f.noise.scroll_speed = 1.0;
    f.noise.octaves = 2;
    f
}

#[test]
fn noise_repeats_bit_for_bit_and_scrolls_with_the_emitters_time() {
    let mut e = emitter(noisy());
    e.shape = rusty::components::particle::EmitShape::Sphere { radius: 1.0 };
    let first = run(e.clone(), 60);
    assert_eq!(first, run(e.clone(), 60));
    assert!(first[0].1.length() > 0.01, "noise pushed: {first:?}");
    e.forces.noise.scroll_speed = 0.0;
    assert_ne!(first, run(e, 60), "the field moved over the second");
}

#[test]
fn an_emitter_with_every_force_off_steps_as_it_always_did() {
    let mut e = emitter(ParticleForces::default());
    e.speed = Range::new(1.0, 2.0);
    e.shape = rusty::components::particle::EmitShape::Sphere { radius: 1.0 };
    e.gravity = Vec3::new(0.3, -9.81, 0.0);
    let plain = run(e.clone(), 60);
    // Settings that say nothing at strength 0.
    e.forces.noise.frequency = 7.0;
    e.forces.vortex.axis = Vec3::X;
    e.forces.attract.point = Vec3::ONE;
    assert_eq!(plain, run(e, 60));
}

#[test]
fn the_particles_api_writes_each_force_and_keeps_what_it_is_not_given() {
    let scene = Rc::new(RefCell::new(Scene::new()));
    let id = scene.borrow_mut().add_entity("Smoke".to_string());
    scene
        .borrow_mut()
        .world
        .set_particles(id, Some(ParticleEmitterComponent::default()));
    let lua = Lua::new();
    rusty::script::api::particle::register(&lua, bind(&lua, &scene)).unwrap();
    lua.load(format!(
        r#"
        Particles.SetNoise({id}, 2, {{ frequency = 3, scroll_speed = 0.5, octaves = 2 }})
        Particles.SetNoise({id}, 4)
        Particles.SetForce({id}, 1, 2, 3)
        Particles.SetVortex({id}, 5, {{ pull = 1, z = 1 }})
        Particles.SetAttract({id}, 6, {{ y = 2, radius = -1 }})
    "#
    ))
    .exec()
    .unwrap();
    let scene = scene.borrow();
    let f = scene.world.particles(id).unwrap().forces.clone();
    assert_eq!((f.noise.strength, f.noise.frequency), (4.0, 3.0));
    assert_eq!((f.noise.scroll_speed, f.noise.octaves), (0.5, 2));
    assert_eq!(f.force.acceleration, Vec3::new(1.0, 2.0, 3.0));
    assert_eq!((f.vortex.strength, f.vortex.pull), (5.0, 1.0));
    assert_eq!(f.vortex.axis, Vec3::new(0.0, 1.0, 1.0));
    assert_eq!((f.attract.strength, f.attract.radius), (6.0, 0.0));
    assert_eq!(f.attract.point, Vec3::Y * 2.0);
}
