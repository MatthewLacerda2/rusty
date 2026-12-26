//! The *Trails* module through the real play loop: a bouncing particle's trail follows its
//! path and fades after it, the same run records the same points, off changes nothing, and a
//! scripted write keeps each trail with its particle.

mod api;
#[cfg(feature = "dev")]
mod lifecycle;
mod sim;

use std::cell::RefCell;
use std::rc::Rc;

use glam::Vec3;
use rusty::app::GameWorld;
use rusty::components::particle::{CollisionResponse, ParticleEmitterComponent};
use rusty::core::curve::Range;
use rusty::scene::Scene;

pub type Shared = Rc<RefCell<Scene>>;

/// One particle thrown at a floor 1 m below, bouncing, that lives half a second.
pub fn thrown(ratio: f32) -> ParticleEmitterComponent {
    let mut e = ParticleEmitterComponent {
        rate: 0.0,
        speed: Range::constant(6.0),
        direction: Vec3::new(0.3, -1.0, 0.0),
        spread: 0.0,
        lifetime: Range::constant(0.5),
        collision: CollisionResponse::Bounce,
        bounciness: 1.0,
        ..Default::default()
    };
    e.trails.ratio = ratio;
    e.trails.time = 0.25;
    e.trails.min_vertex_distance = 0.0;
    e
}

pub fn play(e: ParticleEmitterComponent, count: u32) -> (GameWorld, Shared, u32) {
    let mut scene = Scene::new();
    let floor = scene.add_entity("Floor".to_string());
    scene.world.transform_mut(floor).unwrap().position = Vec3::new(0.0, -1.5, 0.0);
    scene.world.transform_mut(floor).unwrap().scale = Vec3::new(20.0, 1.0, 20.0);
    scene
        .world
        .set_collider(floor, Some(rusty::edit::authoring::default_collider()));
    let id = scene.add_entity("Sparks".to_string());
    scene.world.set_particles(id, Some(e));
    let scene = Rc::new(RefCell::new(scene));
    let game = crate::play::playing(scene.clone(), 20.0);
    {
        let mut scene = scene.borrow_mut();
        let frame = scene.world.emitter_frame(id);
        scene.world.particles_mut(id).unwrap().emit_at(frame, count);
    }
    (game, scene, id)
}

/// The particles' positions and the trails' paths, head first.
pub fn state(scene: &Shared, id: u32) -> (Vec<Vec3>, Vec<Vec<Vec3>>) {
    let scene = scene.borrow();
    let e = scene.world.particles(id).unwrap();
    let at = e.runtime.particles.iter().map(|p| p.position).collect();
    (at, e.runtime.trails.paths(&e.runtime.particles))
}
