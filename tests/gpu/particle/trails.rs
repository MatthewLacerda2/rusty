//! A bouncing particle's trail draws the path it took, both sides of the bounce, and is
//! gone once its points have faded. The particle itself has size 0: only the trail shows.

use std::cell::RefCell;
use std::rc::Rc;

use glam::Vec3;
use rusty::components::particle::{CollisionResponse, ParticleEmitterComponent};
use rusty::components::RibbonStyle;
use rusty::core::curve::Range;
use rusty::dev::capture::CaptureHost;
use rusty::scene::Scene;

use super::super::fog::scene::{shot, wall_scene};
use super::scene::{is_red, RED};

/// Thrown right and down from the upper left, onto a floor under the view axis.
fn scene() -> (Scene, u32) {
    let mut scene = wall_scene(20.0, [0.0, 0.0, 0.0]);
    let floor = scene.add_entity("Floor".to_string());
    scene.world.transform_mut(floor).unwrap().position = Vec3::new(0.0, -2.0, -5.0);
    scene.world.transform_mut(floor).unwrap().scale = Vec3::new(20.0, 1.0, 4.0);
    scene
        .world
        .set_collider(floor, Some(rusty::edit::authoring::default_collider()));
    let id = scene.add_entity("Spark".to_string());
    scene.world.transform_mut(id).unwrap().position = Vec3::new(-3.0, 1.5, -5.0);
    let mut emitter = ParticleEmitterComponent {
        rate: 0.0,
        speed: Range::constant(8.0),
        direction: Vec3::new(1.0, -1.0, 0.0),
        spread: 0.0,
        size: Range::constant(0.0),
        lifetime: Range::constant(0.9),
        collision: CollisionResponse::Bounce,
        bounciness: 1.0,
        ..Default::default()
    };
    emitter.trails.ratio = 1.0;
    emitter.trails.time = 2.0;
    emitter.trails.style = RibbonStyle::solid(0.4, RED);
    scene.world.set_particles(id, Some(emitter));
    (scene, id)
}

/// Red pixels left and right of the view's middle column.
fn red(host: &mut CaptureHost, scene: &Scene, name: &str) -> Option<(usize, usize)> {
    let image = shot(host, scene, name)?;
    let half = image.width() / 2;
    let count = |left: bool| {
        let side = image.enumerate_pixels().filter(|p| (p.0 < half) == left);
        side.filter(|p| is_red(p.2 .0)).count()
    };
    Some((count(true), count(false)))
}

#[test]
fn gpu_a_bouncing_particles_trail_draws_its_path_until_it_fades() {
    let (scene, id) = scene();
    let scene = Rc::new(RefCell::new(scene));
    let mut game = crate::play::playing(scene.clone(), 20.0);
    {
        let mut scene = scene.borrow_mut();
        let frame = scene.world.emitter_frame(id);
        scene.world.particles_mut(id).unwrap().emit_at(frame, 1);
    }
    let mut host = CaptureHost::new();
    crate::play::run(&mut game, 66);
    assert_eq!(scene.borrow().world.particles(id).unwrap().live_count(), 0);
    let Some((left, right)) = red(&mut host, &scene.borrow(), "trail_bounced") else {
        return;
    };
    assert!(left > 50 && right > 50, "both legs draw: {left}, {right}");
    crate::play::run(&mut game, 150);
    let faded = red(&mut host, &scene.borrow(), "trail_faded").unwrap();
    assert_eq!(faded, (0, 0));
}
