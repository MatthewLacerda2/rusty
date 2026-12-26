//! Ribbons keep their buffers from camera to camera and frame to frame: each camera of a
//! stack must still draw its own.

use crate::{readback, RenderView, Renderer, OFFSCREEN_FORMAT};
use glam::Vec3;
use rusty_components::ribbon::LineComponent;
use rusty_components::{CameraComponent, ClearFlags, RibbonStyle};
use rusty_scene::{Camera, Scene};

const RES: u32 = 64;

fn camera(scene: &mut Scene, layer: u8, order: i32, clear_flags: ClearFlags) {
    let id = scene.add_entity(format!("Camera {order}"));
    let camera = CameraComponent {
        culling_mask: 1 << layer,
        render_order: order,
        clear_flags,
        ..CameraComponent::default()
    };
    scene.world.set_camera(id, Some(camera));
}

/// A level line `y` above the view axis, seen only by the camera of `layer`.
fn line(scene: &mut Scene, layer: u8, y: f32, color: [f32; 4]) -> u32 {
    let id = scene.add_entity(format!("Line {layer}"));
    scene.world.set_layer(id, layer);
    let line = LineComponent {
        positions: vec![Vec3::new(-3.0, y, -3.0), Vec3::new(3.0, y, -3.0)],
        style: RibbonStyle::solid(0.5, color),
        ..LineComponent::default()
    };
    scene.world.set_line(id, Some(line));
    id
}

/// Mostly red and mostly green pixels in the upper and lower halves of a game frame.
fn seen(r: &mut Renderer, view: &mut RenderView, scene: &Scene) -> [(usize, usize); 2] {
    let out = view.color_target_view().unwrap();
    let eye = Camera::new(Vec3::ZERO, -90.0, 0.0);
    r.render(view, scene, &eye, &out, false);
    let target = view.color_target().unwrap();
    let px = readback::read_texture_rgba8(&r.device, &r.queue, target, RES, RES);
    let count = |half: &[u8]| {
        let is = |a: usize, b: usize| {
            let pixels = half.chunks_exact(4);
            pixels.filter(|p| p[a] > 100 && p[b] < 60).count()
        };
        (is(0, 1), is(1, 0))
    };
    let (upper, lower) = px.split_at(px.len() / 2);
    [count(upper), count(lower)]
}

#[test]
fn gpu_each_camera_of_a_stack_draws_its_own_ribbons_from_the_kept_buffers() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let mut scene = Scene::new();
    scene.skybox_path = String::new();
    camera(&mut scene, 1, 0, ClearFlags::SolidColor);
    camera(&mut scene, 2, 1, ClearFlags::DepthOnly);
    line(&mut scene, 1, 0.8, [1.0, 0.0, 0.0, 1.0]);
    let green = line(&mut scene, 2, -0.8, [0.0, 1.0, 0.0, 1.0]);
    let mut view = RenderView::offscreen(&r.device, OFFSCREEN_FORMAT, RES, RES);
    for frame in 0..2 {
        let [upper, lower] = seen(&mut r, &mut view, &scene);
        assert!(upper.0 > 100 && upper.1 == 0, "frame {frame}: {upper:?}");
        assert!(lower.1 > 100 && lower.0 == 0, "frame {frame}: {lower:?}");
    }
    scene.world.set_line(green, None);
    let [upper, lower] = seen(&mut r, &mut view, &scene);
    assert!(upper.0 > 100, "the line left still draws: {upper:?}");
    assert_eq!(lower, (0, 0), "nothing kept of the line removed");
}
