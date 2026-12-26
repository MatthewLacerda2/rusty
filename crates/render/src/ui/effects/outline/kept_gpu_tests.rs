//! What makes a kept blur, reuses it, makes it again and lets it go.

use glam::{Vec2, Vec4};

use super::gpu_fixture::{disc, green};
use crate::ui::effects::gpu_fixture::{canvas, element, Frames, SIZE};
use crate::Renderer;
use rusty_asset::MapRef;
use rusty_scene::Scene;

/// Passes drawn, blurs kept, scratch targets held.
fn frame(r: &mut Renderer, frames: &mut Frames, scene: &Scene) -> (u32, usize, usize) {
    frames.frame(r, scene);
    let (kept, scratch) = frames.view.ui.effects.outlines.held();
    let passes = r.frame_counters.ui_outline_passes;
    assert_eq!(passes, frames.view.ui.last_outline_passes());
    (passes, kept, scratch)
}

fn icons(path: &str, n: usize) -> (Scene, Vec<u32>) {
    let (mut scene, root) = canvas();
    let mut ids = Vec::new();
    for i in 0..n {
        let id = element(&mut scene, root, [i as f32 * 30.0, 16.0, 24.0, 24.0]);
        let mut image = scene.world.image_mut(id).expect("image");
        (image.texture, image.glow) = (Some(path.into()), green(6.0));
        drop(image);
        ids.push(id);
    }
    (scene, ids)
}

/// The outline drawn, one level down and back up.
const ONE: u32 = 3;

#[test]
fn gpu_a_blur_is_made_once_shared_and_reused_while_the_picture_is_the_same() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(SIZE, SIZE) else {
        return;
    };
    let (mut scene, ids) = icons(&disc("shared.png"), 2);
    let mut frames = Frames::new(&r);
    assert_eq!(
        frame(&mut r, &mut frames, &scene),
        (ONE, 1, 1),
        "one for both"
    );
    assert_eq!(frame(&mut r, &mut frames, &scene), (0, 1, 0), "a still HUD");
    let mut rt = scene.world.rect_transform_mut(ids[0]).expect("rect");
    rt.anchored_position = Vec2::new(3.0, 20.0);
    drop(rt);
    let turn = glam::Quat::from_rotation_z(0.5);
    scene
        .world
        .transform_mut(ids[0])
        .expect("transform")
        .rotation = turn;
    let mut image = scene.world.image_mut(ids[0]).expect("image");
    (image.color, image.glow.intensity) = (Vec4::splat(0.5), 2.0);
    image.glow.color = Vec4::new(1.0, 0.0, 0.0, 0.5);
    drop(image);
    let moved = frame(&mut r, &mut frames, &scene);
    assert_eq!(moved, (0, 1, 0), "moved, turned, tinted");
    scene.world.image_mut(ids[0]).expect("image").glow.size = 7.0;
    assert_eq!(frame(&mut r, &mut frames, &scene).0, ONE, "another size");
    assert_eq!(frame(&mut r, &mut frames, &scene), (0, 2, 0));
}

#[test]
fn gpu_a_blur_is_released_with_its_last_user() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(SIZE, SIZE) else {
        return;
    };
    let (mut scene, ids) = icons(&disc("released.png"), 2);
    let mut frames = Frames::new(&r);
    let off = |scene: &mut Scene, id| scene.world.image_mut(id).expect("image").glow.size = 0.0;
    frame(&mut r, &mut frames, &scene);
    let bytes = |r: &Renderer| {
        r.queue.submit([]);
        let held = crate::gpu_memory(&r.device)?;
        held.held
            .iter()
            .find(|row| row.0 == "textures")
            .map(|r| r.1)
    };
    frame(&mut r, &mut frames, &scene);
    let lit = bytes(&r);
    off(&mut scene, ids[0]);
    assert_eq!(frame(&mut r, &mut frames, &scene), (0, 1, 0), "one uses it");
    off(&mut scene, ids[1]);
    assert_eq!(frame(&mut r, &mut frames, &scene), (0, 0, 0), "none does");
    frame(&mut r, &mut frames, &scene);
    if let (Some(lit), Some(dark)) = (lit, bytes(&r)) {
        assert!(lit > dark, "its bytes were in the row: {lit}, {dark}");
    }
    scene.world.image_mut(ids[1]).expect("image").glow = green(6.0);
    assert_eq!(frame(&mut r, &mut frames, &scene).0, ONE, "made again");
    scene.destroy_entity(ids[1]);
    assert_eq!(frame(&mut r, &mut frames, &scene), (0, 0, 0), "destroyed");
}

#[test]
fn gpu_a_reloaded_or_streamed_texture_makes_its_blur_again() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(SIZE, SIZE) else {
        return;
    };
    let path = disc("reloaded.png");
    let (scene, _) = icons(&path, 1);
    let mut frames = Frames::new(&r);
    frame(&mut r, &mut frames, &scene);
    let round = frames.frame(&mut r, &scene).1;
    let square = image::RgbaImage::from_pixel(64, 64, image::Rgba([255; 4]));
    square.save(&path).expect("rewrite the texture");
    r.invalidate_textures(std::slice::from_ref(&path));
    assert_eq!(frame(&mut r, &mut frames, &scene), (ONE, 1, 1), "reloaded");
    assert_eq!(frame(&mut r, &mut frames, &scene), (0, 1, 0));
    // (1, 41): off the rect's corner, dark round the disc and lit round the square.
    let i = ((SIZE as usize - 1 - 41) * SIZE as usize + 1) * 4;
    let now = frames.frame(&mut r, &scene).1;
    let (now, round) = (i32::from(now[i]), i32::from(round[i]));
    assert!(
        now < round - 40,
        "the sky's red under the green: {now}, {round}"
    );

    let map = MapRef::from(path.as_str());
    let made = r.upload_map(&map, rusty_asset::texture_import::TextureKind::Colour);
    r.gpu_textures.insert(map, made.expect("uploaded"));
    assert_eq!(frame(&mut r, &mut frames, &scene), (ONE, 1, 1), "streamed");
}

#[test]
fn gpu_a_live_texture_and_a_moving_fill_make_no_new_targets_each_frame() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(SIZE, SIZE) else {
        return;
    };
    let (mut scene, ids) = icons("rt:live", 1);
    let mut frames = Frames::new(&r);
    frame(&mut r, &mut frames, &scene);
    assert_eq!(frame(&mut r, &mut frames, &scene), (0, 1, 0), "live");
    let still = r.frame_counters.ops.bind_groups_created;
    for amount in [0.9, 0.8, 0.7] {
        let mut image = scene.world.image_mut(ids[0]).expect("image");
        image.image_type = rusty_components::ImageType::Filled;
        image.fill_amount = amount;
        drop(image);
        assert_eq!(frame(&mut r, &mut frames, &scene), (ONE, 1, 1), "{amount}");
    }
    assert_eq!(r.frame_counters.ops.bind_groups_created, still, "reused");
}
