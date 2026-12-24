use glam::{Quat, Vec3};

use super::gpu_fixture::{grey, leaning, shot, walker};
use crate::motion::gpu_fixture::renderer;
use crate::Renderer;
use rusty_scene::{Camera, Scene};

#[test]
fn gpu_grass_that_casts_darkens_the_near_ground_only() {
    let Some(mut r) = renderer() else { return };
    let (mut scene, ground) = grey(6.0);
    leaning(&mut scene, ground);
    for sun in scene.world.ids_with_light() {
        scene.world.transform_mut(sun).unwrap().rotation = Quat::from_rotation_x(-0.5);
    }
    let shadows = |r: &mut Renderer, scene: &Scene| {
        let (px, n) = shot(r, scene, &walker());
        ((n.shadow_draws, n.grass_clumps, n.triangles), px)
    };
    let (off, lit) = shadows(&mut r, &scene);
    scene.world.grass_renderer_mut(ground).unwrap().cast_shadows = true;
    let (on, cast) = shadows(&mut r, &scene);
    assert!(on.0 > off.0 && on.1 == off.1, "{off:?} {on:?}");
    // Of the field's 9,600.
    let clumps = (on.2 - off.2) / 2;
    assert!(clumps > 100 && clumps < 3200, "only near: {clumps}");
    let pixels = lit.chunks(4).zip(cast.chunks(4));
    let darker = pixels.filter(|(l, c)| l[1] > c[1] + 8).count();
    assert!(darker > 15, "{darker} pixels in their shadows");
}

#[test]
fn gpu_grass_at_the_screens_side_casts_as_far_as_the_cascade_reaches() {
    let Some(mut r) = renderer() else { return };
    let (mut scene, ground) = grey(20.0);
    leaning(&mut scene, ground);
    // Its nearest cell starts 7 m to the side: past the first cascade's end, but less deep.
    scene.world.transform_mut(ground).unwrap().position = Vec3::new(-31.0, 0.0, 0.0);
    let mut cam = Camera::new(Vec3::new(0.0, 1.7, 0.0), -90.0, 0.0);
    cam.fov = 120.0;
    let mut seen = |on| {
        scene.world.grass_renderer_mut(ground).unwrap().cast_shadows = on;
        shot(&mut r, &scene, &cam).0
    };
    let (lit, cast) = (seen(false), seen(true));
    let split = r.shadow_renderer.cascades[0].split;
    assert!(split < 7.0, "the field is past it: {split}");
    let pixels = lit.chunks(4).zip(cast.chunks(4));
    let darker = pixels.filter(|(l, c)| l[1] > c[1] + 8).count();
    assert!(darker > 3, "{darker} pixels in their shadows");
}
