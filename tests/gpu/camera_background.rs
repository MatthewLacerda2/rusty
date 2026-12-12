//! A `SolidColor` camera clears to its own background colour: the render texture of a camera
//! with nothing in view shows it, on screen through a UI Image.

use glam::{Vec2, Vec3, Vec4};
use rusty::components::{
    CameraComponent, CanvasComponent, ClearFlags, ImageComponent, RectTransformComponent,
    RenderTarget,
};
use rusty::dev::capture::CaptureHost;
use rusty::dev::screenshot::capture_into;
use rusty::scene::{Camera, Scene};

const SIZE: u32 = 64;

fn scene_with(flags: ClearFlags, background: [f32; 3]) -> Scene {
    let mut scene = Scene::new();
    let cam = scene.add_entity("Cam".to_string());
    let comp = CameraComponent {
        clear_flags: flags,
        background_color: background,
        target_texture: Some(RenderTarget::new("bg", 32, 32)),
        ..Default::default()
    };
    scene.world.set_camera(cam, Some(comp));
    let root = scene.add_entity("Canvas".to_string());
    let canvas = CanvasComponent {
        reference_resolution: Vec2::splat(SIZE as f32),
        ..Default::default()
    };
    scene.world.set_canvas(root, Some(canvas));
    let id = scene.add_entity("Shown".to_string());
    let rect = RectTransformComponent {
        anchor_min: Vec2::ZERO,
        anchor_max: Vec2::ZERO,
        pivot: Vec2::ZERO,
        size_delta: Vec2::splat(SIZE as f32),
        ..RectTransformComponent::default()
    };
    scene.world.set_rect_transform(id, Some(rect));
    let image = ImageComponent {
        color: Vec4::ONE,
        texture: Some("rt:bg".into()),
        ..Default::default()
    };
    scene.world.set_image(id, Some(image));
    scene.set_parent(id, Some(root)).expect("canvas exists");
    scene
}

/// The centre pixel of the Image, or `None` without an adapter.
fn shown(name: &str, scene: &Scene) -> Option<[u8; 3]> {
    let path = crate::temp::dir().join(format!("rusty_camera_background_{name}.png"));
    let mut host = CaptureHost::new();
    let eye = Camera::new(Vec3::new(0.0, 0.0, 6.0), 90.0, 0.0);
    // Two frames: the second samples what the camera drew the frame before.
    for _ in 0..2 {
        if !capture_into(&mut host, scene, &eye, &path, SIZE, SIZE).expect("capture") {
            eprintln!("[camera background] no GPU/software adapter — skipping");
            return None;
        }
    }
    let img = image::open(&path).expect("png").to_rgb8();
    Some(img.get_pixel(SIZE / 2, SIZE / 2).0)
}

fn srgb8(linear: f32) -> f32 {
    let v = linear.clamp(0.0, 1.0);
    let s = if v <= 0.003_130_8 {
        v * 12.92
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    };
    s * 255.0
}

#[test]
fn a_solid_colour_camera_clears_to_its_background() {
    let colour = [0.2, 0.4, 0.8];
    let Some(px) = shown("solid", &scene_with(ClearFlags::SolidColor, colour)) else {
        return;
    };
    for (channel, (got, want)) in px.iter().zip(colour).enumerate() {
        let want = srgb8(want);
        assert!(
            (f32::from(*got) - want).abs() <= 3.0,
            "channel {channel}: got {px:?}, want sRGB {want}"
        );
    }
}

#[test]
fn a_skybox_camera_keeps_the_backdrop_whatever_its_background() {
    let (Some(plain), Some(set)) = (
        shown(
            "sky_default",
            &scene_with(ClearFlags::Skybox, [0.06, 0.06, 0.08]),
        ),
        shown("sky_set", &scene_with(ClearFlags::Skybox, [0.9, 0.1, 0.1])),
    ) else {
        return;
    };
    assert_eq!(plain, set, "the background shows only under SolidColor");
}
