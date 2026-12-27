//! Chips that bounce on a floor come to rest, and never on each other.

use glam::{Quat, Vec3};

use super::{boxes, rig, Rig, DT};
use rusty_components::particle::{CollisionSource, EmitShape, EmitterFrame, ParticleSimulation};
use rusty_components::CollisionResponse;
use rusty_core::curve::{Curve, Range};
use rusty_scene::create::{create_entity, Primitive};
use rusty_scene::Camera;

/// A floor whose top is y = 0, `Static`, seen from above.
fn over_floor(source: CollisionSource) -> Option<Rig> {
    let mut e = boxes(ParticleSimulation::Gpu);
    e.collision = CollisionResponse::Bounce;
    e.collision_source = source;
    e.bounciness = 0.5;
    e.gravity = Vec3::new(0.0, -9.8, 0.0);
    e.size = Range::constant(0.2);
    e.rotation_speed = Curve::constant(360.0);
    e.shape = EmitShape::Box {
        size: Vec3::new(3.0, 0.5, 3.0),
    };
    let mut rig = rig(e)?;
    let floor = create_entity(&mut rig.scene, "Floor", Some(Primitive::Box));
    let mut t = rig.scene.world.transform_mut(floor).expect("placed");
    (t.position, t.scale) = (Vec3::new(0.0, -0.5, 0.0), Vec3::new(20.0, 1.0, 20.0));
    drop(t);
    rig.scene.world.set_static(floor, true);
    rig.camera = Camera::new(Vec3::new(0.0, 4.0, 8.0), -90.0, -25.0);
    Some(rig)
}

#[test]
fn gpu_chips_bounce_and_come_to_rest_still_on_both_collision_sources() {
    for source in [CollisionSource::Depth, CollisionSource::Static] {
        let Some(mut rig) = over_floor(source) else {
            return;
        };
        rig.render();
        rig.emit_at(Vec3::Y * 2.0, 30);
        let (mut low, mut rising) = (f32::MAX, 0);
        for _ in 0..240 {
            rig.tick();
            rig.render();
            let chips = rig.particles();
            let live = chips.iter().filter(|p| p.alive());
            low = live.clone().map(|p| p.position[1]).fold(low, f32::min);
            rising += live.filter(|p| p.velocity[1] > 1.0).count();
        }
        assert!(low > -0.02, "{source:?}: none sinks: {low}");
        assert!(rising > 100, "{source:?}: they bounce: {rising}");
        let rested = rig.particles();
        for _ in 0..60 {
            rig.tick();
            rig.render();
        }
        for (was, is) in rested.iter().zip(rig.particles()).take(30) {
            let up = is.position[1];
            assert!(up < 0.05, "{source:?}: on the floor, not a chip: {up}");
            assert!(was.rotation > 1.0, "{source:?}: it spun as it fell");
            let turned = (is.rotation - was.rotation).abs();
            assert!(turned < 1e-4, "{source:?}: it lies still: {turned}");
        }
    }
}

/// A slab of the same kind hangs in the way, drawn over the floor the camera sees.
#[test]
fn gpu_a_chip_falls_through_another_emitters_mesh() {
    let Some(mut rig) = over_floor(CollisionSource::Depth) else {
        return;
    };
    let slab = rig.scene.add_entity("Slab".to_string());
    let mut hung = boxes(ParticleSimulation::Gpu);
    hung.size = Range::constant(3.0);
    let at = EmitterFrame::new(Vec3::Y * 2.0, Quat::IDENTITY, Vec3::ONE);
    hung.carry_to(at);
    hung.emit_at(at, 1);
    hung.runtime.gpu.step(DT);
    rig.scene.world.set_particles(slab, Some(hung));
    rig.edit(|e| e.ensure_initialized());
    rig.render();
    rig.render();
    assert_eq!(rig.drawn(), 1, "the slab is drawn");
    rig.emit_at(Vec3::Y * 6.0, 10);
    for _ in 0..300 {
        rig.tick();
        rig.render();
    }
    let chips = rig.particles();
    let highest = chips.iter().take(10).map(|p| p.position[1]);
    let highest = highest.fold(f32::MIN, f32::max);
    assert!(highest.abs() < 0.3, "all are on the floor: {highest}");
}
