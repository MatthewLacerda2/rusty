//! `Static` on a slope: a particle that settles stays where it is, rather than creeping
//! down it.

use glam::{Quat, Vec3};

use super::{falling, rig};
use rusty_components::particle::{CollisionSource, ParticleEmitterComponent};
use rusty_components::CollisionResponse::Bounce;
use rusty_scene::Camera;

#[test]
fn gpu_a_static_particle_at_rest_on_a_slope_does_not_creep() {
    let ramp = |degrees: f32, bounciness| {
        let e = ParticleEmitterComponent {
            collision_source: CollisionSource::Static,
            ..falling(Bounce, bounciness)
        };
        (e, Quat::from_rotation_z(degrees.to_radians()))
    };
    let at = Vec3::new(0.0, 1.0, 0.0);
    let (e, _) = ramp(0.0, 0.0);
    let Some(mut r) = rig(e, at, Quat::IDENTITY) else {
        return;
    };
    // On 45 degrees and past it, a tick's fall is less than `OFF` square off the slope.
    for (degrees, bounciness) in [(30.0, 0.0), (30.0, 0.5), (45.0, 0.0), (60.0, 0.5)] {
        let (e, tilt) = ramp(degrees, bounciness);
        r = r.again(e, at);
        let floor = r.scene.world.ids_with_mesh()[0];
        r.scene.world.set_static(floor, true);
        let mut t = r.scene.world.transform_mut(floor).expect("placed");
        // Turned about the origin, so the ramp's face passes through it.
        (t.position, t.rotation) = (tilt * t.position, tilt);
        drop(t);
        r.camera = Camera::new(Vec3::new(0.0, 4.0, 8.0), 90.0, 0.0);
        r.run(150);
        let settled = r.particle().1;
        r.run(600);
        let at = r.particle().1;
        let up = tilt * Vec3::Y;
        let off = at.dot(up);
        assert!(
            (at - settled).length() < 2e-3,
            "{degrees} at {bounciness} creeps: {settled} to {at}"
        );
        assert!(
            (-0.001..0.01).contains(&off),
            "{degrees} at {bounciness}: {off} off the ramp"
        );
    }
}
