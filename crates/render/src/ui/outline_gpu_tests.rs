//! An Image's blurred glow, where the renderer's own textures, memory rows and world pass have a
//! part in it. Bounds measured on lavapipe.

use glam::{Vec2, Vec3, Vec4};

use crate::{readback, RenderView, Renderer, OFFSCREEN_FORMAT};
use rusty_asset::MapRef;
use rusty_components::{
    CanvasComponent, CanvasRenderMode, ImageComponent, RectTransformComponent, ShapeGlow,
};
use rusty_scene::{Camera, Scene};

const SIZE: u32 = 64;

/// An opaque white disc filling a clear square.
fn disc(name: &str) -> String {
    let path = rusty_test_support::temp::dir().join(name);
    let image = image::RgbaImage::from_fn(64, 64, |x, y| {
        let from = Vec2::new(x as f32 - 31.5, y as f32 - 31.5).length();
        image::Rgba([255, 255, 255, if from < 32.0 { 255 } else { 0 }])
    });
    image.save(&path).expect("write the disc");
    path.to_string_lossy().into_owned()
}

/// A canvas and one image on it, 32 units square in its middle; its id.
fn icon(mode: CanvasRenderMode, image: ImageComponent) -> (Scene, u32) {
    let mut scene = Scene::new();
    let root = scene.add_entity("Canvas".to_string());
    let canvas = CanvasComponent {
        reference_resolution: Vec2::splat(SIZE as f32),
        render_mode: mode,
        ..Default::default()
    };
    scene.world.set_canvas(root, Some(canvas));
    let id = scene.add_entity("Icon".to_string());
    let rect = RectTransformComponent {
        anchor_min: Vec2::ZERO,
        anchor_max: Vec2::ZERO,
        pivot: Vec2::ZERO,
        anchored_position: Vec2::splat(16.0),
        size_delta: Vec2::splat(32.0),
        ..Default::default()
    };
    scene.world.set_rect_transform(id, Some(rect));
    scene.world.set_image(id, Some(image));
    scene.set_parent(id, Some(root)).expect("the canvas exists");
    (scene, id)
}

/// With a green glow.
fn image(texture: &str, size: f32) -> ImageComponent {
    ImageComponent {
        texture: Some(texture.into()),
        glow: ShapeGlow {
            size,
            color: Vec4::new(0.0, 1.0, 0.0, 1.0),
            ..Default::default()
        },
        ..Default::default()
    }
}

fn view(r: &Renderer) -> RenderView {
    RenderView::offscreen(&r.device, OFFSCREEN_FORMAT, SIZE, SIZE)
}

/// The outline passes drawn, and the pixels.
fn frame(r: &mut Renderer, view: &mut RenderView, scene: &Scene) -> (u32, Vec<u8>) {
    let out = view.color_target_view().expect("offscreen target");
    let camera = Camera::new(Vec3::new(0.0, 0.0, 5.0), -90.0, 0.0);
    r.render(view, scene, &camera, &out, false);
    let target = view.color_target().expect("target");
    let pixels = readback::read_texture_rgba8(&r.device, &r.queue, target, SIZE, SIZE);
    (r.frame_counters.ui_outline_passes, pixels)
}

/// Red and green at a point, y up.
fn at(img: &[u8], x: usize, y: usize) -> (u8, u8) {
    let i = ((SIZE as usize - 1 - y) * SIZE as usize + x) * 4;
    (img[i], img[i + 1])
}

#[test]
fn gpu_a_reloaded_or_streamed_texture_makes_its_blur_again() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(SIZE, SIZE) else {
        return;
    };
    let path = disc("reloaded.png");
    let (scene, _) = icon(CanvasRenderMode::default(), image(&path, 6.0));
    let mut view = view(&r);
    frame(&mut r, &mut view, &scene);
    let (still, round) = frame(&mut r, &mut view, &scene);
    assert_eq!(still, 0, "kept");
    let square = image::RgbaImage::from_pixel(64, 64, image::Rgba([255; 4]));
    square.save(&path).expect("rewrite the texture");
    r.invalidate_textures(std::slice::from_ref(&path));
    assert_eq!(frame(&mut r, &mut view, &scene).0, 3, "reloaded");
    let now = frame(&mut r, &mut view, &scene).1;
    // Off the rect's corner, dark round the disc and lit round the square.
    let (now, round) = (at(&now, 17, 49).0, at(&round, 17, 49).0);
    let less = round.saturating_sub(now);
    assert!(less > 40, "the sky's red under the green: {now}, {round}");

    let map = MapRef::from(path.as_str());
    let made = r.upload_map(&map, rusty_asset::texture_import::TextureKind::Colour);
    r.gpu_textures.insert(map, made.expect("uploaded"));
    assert_eq!(frame(&mut r, &mut view, &scene).0, 3, "streamed");
}

#[test]
fn gpu_a_kept_blur_is_in_the_textures_row_until_its_last_user_goes() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(SIZE, SIZE) else {
        return;
    };
    let glowing = image(&disc("released.png"), 6.0);
    let (mut scene, id) = icon(CanvasRenderMode::default(), glowing);
    let mut view = view(&r);
    let mut bytes = |r: &mut Renderer, scene: &Scene| {
        for _ in 0..2 {
            frame(r, &mut view, scene);
        }
        r.queue.submit([]);
        let held = crate::gpu_memory(&r.device)?.held;
        held.iter().find(|row| row.0 == "textures").map(|r| r.1)
    };
    let lit = bytes(&mut r, &scene);
    scene.world.image_mut(id).expect("image").glow.size = 0.0;
    if let (Some(lit), Some(dark)) = (lit, bytes(&mut r, &scene)) {
        assert!(lit > dark, "its bytes were in the row: {lit}, {dark}");
    }
}

#[test]
fn gpu_a_canvas_in_the_world_glows_too() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(SIZE, SIZE) else {
        return;
    };
    let path = disc("world.png");
    let mut lit = |size: f32| {
        let mut red = image(&path, size);
        red.color = Vec4::new(1.0, 0.0, 0.0, 1.0);
        let (mut scene, _) = icon(CanvasRenderMode::ScreenSpaceCamera, red);
        crate::test_gpu::black_sky(&mut scene);
        let mut view = view(&r);
        at(&frame(&mut r, &mut view, &scene).1, 50, 32).1
    };
    let (dark, glow) = (lit(0.0), lit(6.0));
    assert!(glow > dark + 60, "past the disc: {dark}, {glow}");
}
