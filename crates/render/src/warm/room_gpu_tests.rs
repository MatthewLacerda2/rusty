use crate::{RenderView, OFFSCREEN_FORMAT};
use rusty_scene::create::{create_entity, Primitive};
use rusty_scene::{Camera, Scene};

/// The drawing scene's records are in the grown buffers, not only the room.
#[test]
fn gpu_room_made_for_a_load_keeps_what_the_drawing_scene_holds() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(16, 16) else {
        return;
    };
    let mut scene = Scene::new();
    scene.skybox_path = String::new();
    create_entity(&mut scene, "Box", Some(Primitive::Box));
    let camera = Camera::new(glam::Vec3::new(0.0, 0.0, 4.0), -90.0, 0.0);
    let mut view = RenderView::offscreen(&r.device, OFFSCREEN_FORMAT, 16, 16);
    let out = view.color_target_view().unwrap();
    r.render(&mut view, &scene, &camera, &out, false);
    let sizes = |r: &crate::Renderer| {
        let tables = r.draw_buffers.shade_buffers();
        [tables.0.size(), tables.1.size()]
    };
    let (objects, records, before) = (r.objects_on_gpu(), r.records_on_gpu(), sizes(&r));
    r.warm_records(5000, 500);
    let after = sizes(&r);
    assert!(after[0] > before[0] && after[1] > before[1], "{after:?}");
    assert_eq!(r.objects_on_gpu(), objects);
    assert!(r.records_on_gpu() == records);
    r.render(&mut view, &scene, &camera, &out, false);
    assert_eq!(r.frame_counters.ops.buffers_grown, 0);
}
