//! A Mask decides where its subtree shows, not how faded it is.
use glam::Vec4;
use rusty_components::{CanvasGroupComponent, GradientStop, UiGradient};
use rusty_scene::Scene;

use super::gpu_fixture::{canvas, element, hidden_mask, Frames, SIZE};

const FULL: [f32; 4] = [0.0, 0.0, SIZE as f32, SIZE as f32];
const RED: Vec4 = Vec4::new(1.0, 0.0, 0.0, 1.0);

/// A canvas with a group (alpha `group`), under it a hidden Mask whose graphic is `paint`, and a
/// red child; the frame's pixels come back (empty without a GPU).
fn frame(group: f32, paint: impl Fn(&mut Scene, u32)) -> Vec<u8> {
    let Some(mut renderer) = crate::test_gpu::headless_or_skip(SIZE, SIZE) else {
        return Vec::new();
    };
    let (mut scene, root) = canvas();
    let g = element(&mut scene, root, FULL);
    scene.world.set_image(g, None);
    let alpha = CanvasGroupComponent {
        alpha: group,
        ..Default::default()
    };
    scene.world.set_canvas_group(g, Some(alpha));
    let mask = element(&mut scene, g, FULL);
    hidden_mask(&mut scene, mask);
    paint(&mut scene, mask);
    let child = element(&mut scene, mask, FULL);
    scene.world.image_mut(child).expect("image").color = RED;
    Frames::new(&renderer).frame(&mut renderer, &scene).1
}

fn colour(a: f32) -> impl Fn(&mut Scene, u32) {
    move |scene, mask| scene.world.image_mut(mask).expect("image").color.w = a
}

fn px(img: &[u8], x: usize, y: usize) -> [u8; 4] {
    let i = (y * SIZE as usize + x) * 4;
    [img[i], img[i + 1], img[i + 2], img[i + 3]]
}

#[test]
fn gpu_a_translucent_mask_graphic_shows_its_child_in_full() {
    let solid = frame(1.0, colour(1.0));
    let faded = frame(1.0, colour(0.55));
    let clear = frame(1.0, colour(0.0));
    if solid.is_empty() {
        return;
    }
    assert_eq!(px(&faded, 32, 32), px(&solid, 32, 32), "colour alpha 0.55");
    assert_eq!(px(&clear, 32, 32), px(&solid, 32, 32), "colour alpha 0");
}

#[test]
fn gpu_a_group_fades_the_child_once_not_twice_under_a_mask() {
    let full = frame(1.0, colour(1.0));
    let half = frame(0.5, colour(1.0));
    let half_faded = frame(0.5, colour(0.5));
    if full.is_empty() {
        return;
    }
    assert_ne!(px(&half, 32, 32), px(&full, 32, 32), "the group fades");
    assert_eq!(px(&half_faded, 32, 32), px(&half, 32, 32), "once: 0.5");
}

#[test]
fn gpu_a_gradient_alpha_still_feathers_the_mask() {
    let ramp = |scene: &mut Scene, mask: u32| {
        let stop = |t, a| GradientStop {
            t,
            color: Vec4::new(1.0, 1.0, 1.0, a),
        };
        let mut image = scene.world.image_mut(mask).expect("image");
        image.color.w = 0.5;
        image.gradient = Some(UiGradient {
            stops: vec![stop(0.0, 0.0), stop(1.0, 1.0)],
            ..Default::default()
        });
    };
    let img = frame(1.0, ramp);
    if img.is_empty() {
        return;
    }
    let [r, g, _, _] = px(&img, 2, 32);
    assert!(r.abs_diff(g) < 40, "the clear end hides the red child");
    assert!(
        px(&img, 61, 32)[1] < 40,
        "the opaque end shows the red child"
    );
}

#[test]
fn gpu_a_mask_is_not_redrawn_for_its_colour_alpha() {
    let Some(mut renderer) = crate::test_gpu::headless_or_skip(SIZE, SIZE) else {
        return;
    };
    let (mut scene, _, mask, _) = super::gpu_fixture::minimap();
    let mut frames = Frames::new(&renderer);
    frames.frame(&mut renderer, &scene);
    scene.world.shape_mut(mask).expect("shape").color.w = 0.5;
    assert_eq!(frames.frame(&mut renderer, &scene).0, 0, "colour alpha");
}
