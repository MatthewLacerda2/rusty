use super::*;
use rusty_scene::create::create_live_light;

const HALF: f32 = 8.0;

/// The floor straight down from under the crown.
fn ground(host: &mut CaptureHost, scene: &mut Scene) -> Vec<u8> {
    let mut camera = Camera::new(Vec3::new(7.0, 0.5, 0.0), -90.0, -89.9);
    camera.projection = Projection::Orthographic { size: HALF };
    shot(host, scene, "Shaded", &camera)
}

/// Square metres of `frame` darker than `lit`, the floor without the tree.
fn shaded(frame: &[u8], lit: &[u8]) -> f32 {
    let pairs = frame.chunks(4).zip(lit.chunks(4));
    let dark = pairs.filter(|(a, b)| b[1] > a[1].saturating_add(20));
    dark.count() as f32 / (RES * RES) as f32 * (2.0 * HALF).powi(2)
}

/// A sun and a spot, each to the side of the camera that picks the level.
#[test]
fn gpu_a_picture_casts_its_mesh_s_shadow_from_each_light() {
    let named = Named::new("shade");
    let mut scene = dark();
    let floor = create_entity(&mut scene, "Floor", Some(Primitive::Plane));
    scene.world.transform_mut(floor).unwrap().scale = Vec3::new(4.0, 1.0, 4.0);
    let root = tree(&mut scene);
    let Some((mut host, _)) = baked(&mut scene, root, &named) else {
        return;
    };
    // Toward +X, 17 degrees down: a card has no depth to lengthen a steeper shadow by.
    let travel = Vec3::new(1.0, -0.3, 0.0).normalize();
    for kind in [Primitive::DirectionalLight, Primitive::SpotLight] {
        let lamp = create_live_light(&mut scene, "Lamp", kind);
        let mut t = scene.world.transform_mut(lamp).unwrap();
        t.position = Vec3::Y * 2.5 - travel * 12.0;
        t.rotation = Quat::from_rotation_arc(Vec3::NEG_Z, travel);
        drop(t);
        let mut light = scene.world.light_mut(lamp).unwrap();
        if kind == Primitive::SpotLight {
            (light.range, light.intensity) = (60.0, 400.0);
            light.cast_shadows = true;
            (light.inner_cone, light.outer_cone) = (30.0, 35.0);
        }
        drop(light);
        scene.world.set_active(root, false);
        let lit = ground(&mut host, &mut scene);
        scene.world.set_active(root, true);
        let [mesh, picture] = [false, true].map(|picture| {
            show(&mut scene, root, picture);
            shaded(&ground(&mut host, &mut scene), &lit)
        });
        scene.destroy_entity(lamp);
        eprintln!("[impostor] {kind:?}: {mesh} m² by the mesh, {picture} by the picture");
        assert!(
            (mesh - picture).abs() < 0.15 * mesh,
            "{picture}, not {mesh}"
        );
    }
}
