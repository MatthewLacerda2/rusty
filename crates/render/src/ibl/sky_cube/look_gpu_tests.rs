use glam::Vec3;

use super::gpu_tests::{bakes, mirror_face};
use crate::{RenderView, OFFSCREEN_FORMAT};
use rusty_scene::Scene;
use rusty_test_support::panorama::spot;

const SIDE: u32 = 64;

#[test]
fn gpu_a_huge_exposure_draws_no_infinity() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(SIDE, SIDE) else {
        return;
    };
    let mut scene = Scene::new();
    scene.skybox_path = spot("sky_huge.hdr", 60_000.0, 4);
    // Ahead of the camera, and on the cube's -Z face.
    (scene.skybox.exposure, scene.skybox.rotation) = (f32::MAX, 180.0);
    let mut view = RenderView::offscreen(&r.device, OFFSCREEN_FORMAT, SIDE, SIDE);
    bakes(&mut r, &mut view, &scene);
    let bytes = mirror_face(&r, 5);
    let finite = |h: &[u8]| u16::from_le_bytes([h[0], h[1]]) & 0x7c00 != 0x7c00;
    assert!(bytes.chunks_exact(2).all(finite));
    let hdr = &view.post_fx.scene_hdr.texture;
    let sky = crate::readback::read_texture_bytes(&r.device, &r.queue, hdr, (SIDE, SIDE), 8);
    assert!(sky.chunks_exact(2).all(finite));
}

#[test]
fn gpu_a_new_look_rebakes_the_bound_cube_once() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(8, 8) else {
        return;
    };
    let mut view = RenderView::offscreen(&r.device, OFFSCREEN_FORMAT, 8, 8);
    let mut scene = Scene::new();
    assert_eq!(bakes(&mut r, &mut view, &scene), 1, "the procedural sky");
    scene.skybox.rotation = 45.0;
    assert_eq!(bakes(&mut r, &mut view, &scene), 0, "it reads no rotation");
    scene.skybox_path = spot("sky_look.hdr", 1000.0, 4);
    assert_eq!(bakes(&mut r, &mut view, &scene), 1, "the panorama");
    let changes: [fn(&mut Scene); 3] = [
        |s| s.skybox.exposure = 2.0,
        |s| s.skybox.rotation = 90.0,
        |s| s.skybox.tint = Vec3::X,
    ];
    for change in changes {
        change(&mut scene);
        assert_eq!(bakes(&mut r, &mut view, &scene), 1, "{:?}", scene.skybox);
        assert_eq!(bakes(&mut r, &mut view, &scene), 0, "a still sky");
    }
}
