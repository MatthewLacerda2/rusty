use glam::Vec3;

use crate::resources::Resources;
use crate::world::World;
use rusty_components::particle::{
    BirthSource, CollisionResponse, EmitMode, EmitterFrame, Particle, ParticleEmitterComponent,
    SimulationSpace, SubEmitEvent,
};
use rusty_physics::PhysicsWorld;

type Physics = std::rc::Rc<std::cell::RefCell<Option<PhysicsWorld>>>;

pub(crate) fn tick_particles(world: &mut World, res: &mut Resources) {
    let dt = res.frame_dt;
    let mut events = Vec::new();
    {
        let mut scene = world.scene.borrow_mut();
        for id in scene.world.ids_with_particles() {
            if !scene.world.is_active_in_hierarchy(id) {
                continue;
            }
            let origin = scene.world.emitter_frame(id);
            // A `Mesh` shape's target, as the animation step left it this tick.
            let source = match scene.world.particles(id).map(|p| p.active) {
                Some(true) => scene.birth_source(id),
                _ => BirthSource::Shape,
            };
            let Some(mut emitter) = scene.world.particles_mut(id) else {
                continue;
            };
            simulate_emitter(&mut emitter, origin, &source, dt, &res.physics);
            events.append(&mut emitter.runtime.pending);
        }
    }
    dispatch_sub_emitters(world, &events);
}

pub(crate) fn record_particle_trails(world: &mut World, _res: &mut Resources) {
    let mut scene = world.scene.borrow_mut();
    for id in scene.world.ids_with_particles() {
        if !scene.world.is_active_in_hierarchy(id) {
            continue;
        }
        let Some(mut emitter) = scene.world.particles_mut(id) else {
            continue;
        };
        if emitter.on_gpu() {
            continue;
        }
        let e = &mut *emitter;
        let cap = e.max_particles as usize;
        let runtime = &mut e.runtime;
        runtime
            .trails
            .record(&e.trails, &mut runtime.particles, cap);
    }
}

/// After `LateUpdate` and the bone pass, so a gun moved there draws with its flash on it.
pub(crate) fn carry_local_particles(world: &mut World, _res: &mut Resources) {
    let mut scene = world.scene.borrow_mut();
    for id in scene.world.ids_with_particles() {
        let local = scene
            .world
            .particles(id)
            .is_some_and(|p| p.simulation_space == SimulationSpace::Local);
        if !local || !scene.world.is_active_in_hierarchy(id) {
            continue;
        }
        let frame = scene.world.emitter_frame(id);
        if let Some(mut emitter) = scene.world.particles_mut(id) {
            emitter.carry_to(frame);
        }
    }
}

fn dispatch_sub_emitters(world: &mut World, events: &[SubEmitEvent]) {
    if events.is_empty() {
        return;
    }
    let mut scene = world.scene.borrow_mut();
    for e in events {
        if !scene.world.contains(e.target) || !scene.world.is_active_in_hierarchy(e.target) {
            continue;
        }
        scene.emit_sub_particles(e.target, e.position, e.velocity);
    }
}

fn simulate_emitter(
    emitter: &mut ParticleEmitterComponent,
    origin: EmitterFrame,
    source: &BirthSource,
    dt: f32,
    physics: &Physics,
) {
    emitter.ensure_initialized();
    emitter.carry_to(origin);
    // Every particle ages, so a script's earlier read is stale.
    emitter.runtime.revision = emitter.runtime.revision.wrapping_add(1);

    if emitter.active {
        emit(emitter, origin, source, dt);
    }
    // The renderer moves a `Gpu` emitter's particles: here only its tally ages, so it
    // never collides or fires a death or collision sub-emitter.
    if emitter.on_gpu() {
        emitter.runtime.gpu.step(dt);
    } else {
        let runtime = &mut emitter.runtime;
        runtime.trails.advance(dt);
        runtime
            .trails
            .adopt(&emitter.trails, &mut runtime.particles);
        integrate_and_collide(emitter, dt, physics);
        emitter.runtime.time += f64::from(dt);
    }
}

fn emit(
    emitter: &mut ParticleEmitterComponent,
    origin: EmitterFrame,
    source: &BirthSource,
    dt: f32,
) {
    let to_spawn = match emitter.emit_mode {
        EmitMode::Continuous => {
            emitter.runtime.spawn_accum += emitter.rate * dt;
            let n = emitter.runtime.spawn_accum.floor();
            emitter.runtime.spawn_accum -= n;
            n as u32
        }
        EmitMode::Burst => {
            let can_fire = if emitter.looping {
                emitter.live_count() == 0
            } else {
                !emitter.runtime.burst_fired
            };
            if can_fire {
                emitter.runtime.burst_fired = true;
                emitter.burst_count
            } else {
                0
            }
        }
    };

    emitter.emit_from_source(origin, to_spawn, source);
}

fn integrate_and_collide(emitter: &mut ParticleEmitterComponent, dt: f32, physics: &Physics) {
    let (gravity, response) = (emitter.gravity, emitter.collision);
    let (bounciness, subs) = (emitter.bounciness, emitter.sub_emitters);
    let (drag, spin) = (&emitter.drag, &emitter.rotation_speed);
    let (field, force_over_life) = (emitter.force_field(), &emitter.forces.force.over_life);
    let time = emitter.runtime.time as f32;
    let trail_config = &emitter.trails;
    let phys = physics.borrow();
    let inherit = subs.inherit_velocity;
    let runtime = &mut emitter.runtime;
    let (pending, trails) = (&mut runtime.pending, &mut runtime.trails);
    runtime.particles.retain_mut(|p| {
        let t = p.life_t();
        let pushed = field.as_ref().map(|f| {
            let scale = force_over_life.evaluate(t);
            f.acceleration(p.position, scale, time)
        });
        // No force, no sum: such an emitter steps bit for bit as before.
        p.velocity += pushed.map_or(gravity, |a| gravity + a) * dt;
        p.velocity *= (1.0 - drag.evaluate(t) * dt).max(0.0);
        p.rotation += spin.evaluate(t).to_radians() * dt;
        let mut step = p.velocity * dt;

        let mut alive = true;
        let mut stopped = None;
        if response != CollisionResponse::None {
            if let Some(world) = phys.as_ref() {
                if let Some(hit) = resolve_collision(p, &mut step, world, response, bounciness) {
                    alive = hit.survived;
                    stopped = (!hit.survived).then_some(hit.point);
                    let at = Particle {
                        position: hit.point,
                        ..*p
                    };
                    fire(subs.collision, &at, inherit, pending);
                }
            }
        }
        p.position += step;

        p.age += dt;
        let alive = alive && p.age < p.lifetime;
        if !alive {
            // A `Die` hit ends the trail at the surface.
            let position = stopped.unwrap_or(p.position);
            trails.push(trail_config, &Particle { position, ..*p });
            fire(subs.death, p, inherit, pending);
        }
        alive
    });
}

fn fire(target: Option<u32>, p: &Particle, inherit: f32, pending: &mut Vec<SubEmitEvent>) {
    if let Some(target) = target {
        pending.push(SubEmitEvent {
            target,
            position: p.position,
            velocity: p.velocity * inherit,
        });
    }
}

struct Hit {
    point: Vec3,
    survived: bool,
}

fn resolve_collision(
    p: &mut Particle,
    step: &mut Vec3,
    world: &PhysicsWorld,
    response: CollisionResponse,
    bounciness: f32,
) -> Option<Hit> {
    let dist = step.length();
    if dist <= f32::EPSILON {
        return None;
    }
    let dir = *step / dist;
    let (toi, normal) = world
        .cast_ray_with_normal(p.position, dir, dist)
        .filter(|(toi, _)| *toi <= dist)?;
    let point = p.position + dir * toi;

    let survived = match response {
        CollisionResponse::Die => false,
        CollisionResponse::Bounce => {
            *step = dir * (toi * 0.99); // 1% short of the hit: never inside the surface
            let n = normal.normalize_or_zero();
            let reflected = if n == Vec3::ZERO {
                -p.velocity
            } else {
                p.velocity - 2.0 * p.velocity.dot(n) * n
            };
            p.velocity = reflected * bounciness;
            true
        }
        CollisionResponse::None => true,
    };
    Some(Hit { point, survived })
}
