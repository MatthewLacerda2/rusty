use glam::Vec3;

use crate::{RenderView, OFFSCREEN_FORMAT};
use rusty_scene::create::default_post_processing;
use rusty_scene::{Camera, Scene};

#[test]
fn gpu_a_still_grade_is_baked_once_and_a_changed_knob_bakes_again() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(16, 16) else {
        return;
    };
    let mut view = RenderView::offscreen(&r.device, OFFSCREEN_FORMAT, 16, 16);
    let mut scene = Scene::new();
    scene.skybox_path = String::new();
    let id = scene.add_entity("Camera".to_string());
    scene.world.set_camera(id, Some(Default::default()));
    scene
        .world
        .set_post_processing(id, Some(default_post_processing()));
    let cam = Camera::new(Vec3::ZERO, -90.0, 0.0);
    let out = view.color_target_view().unwrap();
    let mut frame = |r: &mut crate::Renderer, scene: &Scene| {
        r.render(&mut view, scene, &cam, &out, false);
        r.frame_counters.grade_lut_bakes
    };
    assert_eq!(frame(&mut r, &scene), 1, "a new view bakes its table");
    assert_eq!(frame(&mut r, &scene), 0, "a still grade does not");
    scene
        .world
        .post_processing_mut(id)
        .unwrap()
        .color_adjustments
        .hue_shift = 30.0;
    assert_eq!(frame(&mut r, &scene), 1, "a changed knob bakes it again");
    assert_eq!(frame(&mut r, &scene), 0);
}
