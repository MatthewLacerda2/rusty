//! Under an orthographic lens the rays are parallel, so the eye says nothing about which way
//! a seen surface faces.

use glam::{Quat, Vec3};

use super::{block, falling, rig};
use rusty_components::{CollisionResponse::Bounce, Projection};
use rusty_scene::Camera;

#[test]
fn gpu_an_orthographic_camera_hits_a_wall_whose_plane_it_stands_behind() {
    let mut e = falling(Bounce, 0.8);
    (e.direction, e.gravity) = (Vec3::NEG_X, Vec3::ZERO);
    let Some(mut r) = rig(e, Vec3::new(14.0, 3.0, 0.0), Quat::IDENTITY) else {
        return;
    };
    // Its face at x = 12, looking at +x; the eye stands at x = 10.
    block(
        &mut r.scene,
        Vec3::new(11.5, 3.0, 0.0),
        Vec3::new(1.0, 6.0, 6.0),
    );
    r.camera = Camera::new(Vec3::new(10.0, 10.0, 0.0), 180.0, -45.0);
    r.camera.projection = Projection::Orthographic { size: 10.0 };
    r.run(60);
    let (_, at, velocity) = r.particle();
    assert!(at.x > 12.0 && velocity.x > 1.0, "{at} {velocity}");
}
