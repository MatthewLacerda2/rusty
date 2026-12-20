use glam::Vec3;

use super::gpu_fixture::{near, shot, wall, RES};
use crate::passes::shadows::cascades::split_distances;
use rusty_components::{LightComponent, ShadowSettings};
use rusty_scene::create::{default_light, Primitive};
use rusty_scene::{Camera, Scene};

/// `ShadowCascades`' tints per cascade, and the tint of no cascade (`docs/api/Camera.md`).
const TINTS: [[u8; 3]; 4] = [[230, 70, 70], [70, 200, 70], [70, 110, 240], [230, 210, 60]];
const NONE: [u8; 3] = [26, 26, 26];

/// The far split of each cascade the renderer fits to the wall-fixture camera, and the shadow
/// distance: the same numbers `cascades::fit` computes, so a depth is in a known cascade.
fn splits() -> (Vec<f32>, f32) {
    let cam = Camera::new(Vec3::ZERO, -90.0, 0.0);
    let distance = ShadowSettings::default().distance;
    let far = distance.min(cam.far).max(cam.near * 2.0);
    let count = ShadowSettings::MAX_CASCADES as usize;
    (split_distances(cam.near, far, count), distance)
}

/// A depth inside cascade `c`, halfway between its near and far split.
fn inside(splits: &[f32], c: usize) -> f32 {
    let lo = if c == 0 {
        Camera::new(Vec3::ZERO, 0.0, 0.0).near
    } else {
        splits[c - 1]
    };
    (lo + splits[c]) / 2.0
}

/// Puts the wall's face at `depth` in front of the camera.
fn place(scene: &mut Scene, depth: f32) {
    let wall_id = scene.find_entity_by_name("Wall").unwrap();
    scene.world.transform_mut(wall_id).unwrap().position.z = -depth;
}

/// A directional sun with shadows on, the one `ShadowCascades` fits its cascades to.
fn add_sun(scene: &mut Scene) -> u32 {
    let sun = rusty_scene::create::create_live_light(scene, "Sun", Primitive::DirectionalLight);
    scene.world.light_mut(sun).unwrap().cast_shadows = true;
    sun
}

#[test]
fn gpu_shadow_cascades_each_cascade_reads_its_own_tint() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let (mut scene, cam) = wall();
    add_sun(&mut scene);
    let (splits, _) = splits();
    for (c, tint) in TINTS.iter().enumerate() {
        let depth = inside(&splits, c);
        place(&mut scene, depth);
        near(
            shot(&mut r, &mut scene, Some(cam), "ShadowCascades"),
            *tint,
            &format!("cascade {c} at {depth} m"),
        );
    }
}

#[test]
fn gpu_shadow_cascades_reads_grey_past_the_shadow_distance_and_with_no_sun() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let (mut scene, cam) = wall();
    let sun = add_sun(&mut scene);
    let (splits, distance) = splits();
    place(&mut scene, distance + 5.0);
    near(
        shot(&mut r, &mut scene, Some(cam), "ShadowCascades"),
        NONE,
        "past the shadow distance",
    );
    scene.world.set_light(sun, None);
    place(&mut scene, inside(&splits, 1));
    near(
        shot(&mut r, &mut scene, Some(cam), "ShadowCascades"),
        NONE,
        "no sun",
    );
}

#[test]
fn gpu_shadow_cascades_shows_a_surface_that_takes_no_shadow_and_an_unlit_one() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let (mut scene, cam) = wall();
    add_sun(&mut scene);
    let (splits, _) = splits();
    place(&mut scene, inside(&splits, 2));
    let wall_id = scene.find_entity_by_name("Wall").unwrap();
    scene.materials.get_mut("Wall").unwrap().receive_shadows = false;
    near(
        shot(&mut r, &mut scene, Some(cam), "ShadowCascades"),
        TINTS[2],
        "receive shadows off",
    );
    scene.materials.get_mut("Wall").unwrap().receive_shadows = true;
    // A light's own mesh runs no light loop (`Variant::Unlit`), as `light_count_tests` sets it.
    let light = LightComponent {
        cast_shadows: false,
        ..default_light()
    };
    scene.world.set_light(wall_id, Some(light));
    near(
        shot(&mut r, &mut scene, Some(cam), "ShadowCascades"),
        TINTS[2],
        "unlit",
    );
}
