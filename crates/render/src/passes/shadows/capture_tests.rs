use glam::{Quat, Vec3};

use super::cache_tests::{shadow_draws, static_yard};
use crate::ibl::cubemap_capture::CaptureLens;
use crate::{RenderView, Renderer, OFFSCREEN_FORMAT};
use rusty_scene::create::{create_entity, Primitive};

#[test]
fn gpu_a_capture_draws_its_own_shadows_and_keeps_the_cameras_bake() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(48, 32) else {
        return;
    };
    let mut view = RenderView::offscreen(&r.device, OFFSCREEN_FORMAT, 48, 32);
    let mut scene = static_yard();
    let sun = scene.world.find_by_name("Sun").expect("the yard's sun");
    scene.world.transform_mut(sun).unwrap().rotation = Quat::from_rotation_x(-0.8);
    let floor = create_entity(&mut scene, "Floor", Some(Primitive::Plane));
    scene.world.transform_mut(floor).unwrap().position.y = -0.5;
    scene.world.set_static(floor, true);
    let home = Vec3::new(0.0, 2.0, 6.0);
    let capture = |r: &mut Renderer, shadows| {
        let lens = CaptureLens {
            shadows,
            ..Default::default()
        };
        let at = Vec3::new(0.0, 3.0, 0.0);
        r.capture_reflection_cubemap(&scene, at, 32, lens).0.faces
    };
    let fresh = capture(&mut r, true);
    assert!(
        fresh != capture(&mut r, false),
        "the crate shades the floor"
    );
    assert!(shadow_draws(&mut r, &mut view, &scene, home) > 0, "bakes");
    assert!(fresh == capture(&mut r, true), "the same after a frame");
    let after = shadow_draws(&mut r, &mut view, &scene, home);
    assert_eq!(after, 0, "the camera's bake outlived the capture");
}
