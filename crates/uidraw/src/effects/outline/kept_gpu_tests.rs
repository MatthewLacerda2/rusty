//! What makes a kept blur, reuses it, makes it again and lets it go.

use glam::{Vec2, Vec4};

use super::gpu_fixture::{disc, green};
use crate::effects::gpu_fixture::{canvas, element, Frames};
use crate::fixture::Stage;
use rusty_scene::Scene;

/// Passes drawn, blurs kept, scratch targets held.
fn frame(r: &mut Stage, frames: &mut Frames, scene: &Scene) -> (u32, usize, usize) {
    frames.frame(r, scene);
    let (kept, scratch) = frames.0.cache.effects.outlines.held();
    (frames.0.cache.last_outline_passes(), kept, scratch)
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
    let Some(mut r) = Stage::or_skip() else {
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
    let Some(mut r) = Stage::or_skip() else {
        return;
    };
    let (mut scene, ids) = icons(&disc("released.png"), 2);
    let mut frames = Frames::new(&r);
    let off = |scene: &mut Scene, id| scene.world.image_mut(id).expect("image").glow.size = 0.0;
    frame(&mut r, &mut frames, &scene);
    off(&mut scene, ids[0]);
    assert_eq!(frame(&mut r, &mut frames, &scene), (0, 1, 0), "one uses it");
    off(&mut scene, ids[1]);
    assert_eq!(frame(&mut r, &mut frames, &scene), (0, 0, 0), "none does");
    scene.world.image_mut(ids[1]).expect("image").glow = green(6.0);
    assert_eq!(frame(&mut r, &mut frames, &scene).0, ONE, "made again");
    scene.destroy_entity(ids[1]);
    assert_eq!(frame(&mut r, &mut frames, &scene), (0, 0, 0), "destroyed");
}

#[test]
fn gpu_a_live_texture_and_a_moving_fill_make_no_new_targets_each_frame() {
    let Some(mut r) = Stage::or_skip() else {
        return;
    };
    let (mut scene, ids) = icons("rt:live", 1);
    let mut frames = Frames::new(&r);
    frame(&mut r, &mut frames, &scene);
    assert_eq!(frame(&mut r, &mut frames, &scene), (0, 1, 0), "live");
    let still = r.ops.bind_groups_created;
    for amount in [0.9, 0.8, 0.7] {
        let mut image = scene.world.image_mut(ids[0]).expect("image");
        image.image_type = rusty_components::ImageType::Filled;
        image.fill_amount = amount;
        drop(image);
        assert_eq!(frame(&mut r, &mut frames, &scene), (ONE, 1, 1), "{amount}");
    }
    assert_eq!(r.ops.bind_groups_created, still, "reused");
}
