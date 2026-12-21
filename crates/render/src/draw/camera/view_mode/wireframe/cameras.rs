//! Two cameras in one frame, one in each mode: the picture-in-picture shows its own.

use glam::{Vec2, Vec3, Vec4};

use super::fixture::{frame, sphere, RES};
use rusty_components::{
    CameraComponent, CanvasComponent, ImageComponent, RectTransformComponent, RenderTarget,
};
use rusty_scene::view_mode::ViewMode;
use rusty_scene::Scene;

/// A UI image on the left half showing the texture camera's view.
fn show_pip(scene: &mut Scene) {
    let root = scene.add_entity("Canvas".into());
    let canvas = CanvasComponent {
        reference_resolution: Vec2::splat(RES as f32),
        ..Default::default()
    };
    scene.world.set_canvas(root, Some(canvas));
    let image = scene.add_entity("PipImage".into());
    let rect = RectTransformComponent {
        anchor_min: Vec2::ZERO,
        anchor_max: Vec2::ZERO,
        pivot: Vec2::ZERO,
        size_delta: Vec2::new(RES as f32 / 2.0, RES as f32),
        ..RectTransformComponent::default()
    };
    scene.world.set_rect_transform(image, Some(rect));
    let picture = ImageComponent {
        color: Vec4::ONE,
        texture: Some("rt:pip".into()),
        ..Default::default()
    };
    scene.world.set_image(image, Some(picture));
    scene.set_parent(image, Some(root)).expect("canvas exists");
}

#[test]
fn gpu_two_cameras_each_draw_their_own_mode() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let mut scene = Scene::new();
    scene.skybox_path = String::new();
    let main = scene.add_entity("Main".into());
    scene.world.set_camera(main, Some(Default::default()));
    sphere(&mut scene, Vec3::new(0.0, 0.0, -3.0), 0.8, (8, 12));
    let pip = scene.add_entity("Pip".into());
    let target = CameraComponent {
        target_texture: Some(RenderTarget::new("pip", 64, 64)),
        ..Default::default()
    };
    scene.world.set_camera(pip, Some(target));
    show_pip(&mut scene);
    let modes = &mut scene.cameras.view_modes;
    modes.set(Some(main), ViewMode::WIREFRAME);
    modes.set(Some(pip), ViewMode::SHADED_WIREFRAME);
    let f = frame(&mut r, &mut scene, Some(main), "Wireframe");
    let (left, right) = (RES / 2, RES);
    let count =
        |lines: Vec<(u32, u32)>, from, to| lines.iter().filter(|p| p.0 >= from && p.0 < to).count();
    assert!(
        count(f.pinks(), 0, left) > 10,
        "the texture camera's pink lines"
    );
    assert_eq!(
        count(f.pinks(), left, right),
        0,
        "none on the main camera's half"
    );
    assert!(
        count(f.whites(), left, right) > 10,
        "the main camera's white lines"
    );
}
