use glam::{Vec2, Vec4};

use crate::ui::effects::gpu_fixture::{canvas, element, Frames, SIZE};
use rusty_components::{
    CanvasGroupComponent, FillMethod, ImageComponent, ImageType, RectMaskComponent, ShapeGlow,
    ShapeShadow, UiBlend,
};
use rusty_scene::Scene;

/// An opaque white disc filling a clear square.
pub(super) fn disc(name: &str) -> String {
    let path = rusty_test_support::temp::dir().join(name);
    let image = image::RgbaImage::from_fn(64, 64, |x, y| {
        let from = Vec2::new(x as f32 - 31.5, y as f32 - 31.5).length();
        image::Rgba([255, 255, 255, if from < 32.0 { 255 } else { 0 }])
    });
    image.save(&path).expect("write the disc");
    path.to_string_lossy().into_owned()
}

pub(super) fn green(size: f32) -> ShapeGlow {
    ShapeGlow {
        size,
        color: Vec4::new(0.0, 1.0, 0.0, 1.0),
        ..Default::default()
    }
}

const RECT: [f32; 4] = [16.0, 16.0, 32.0, 32.0];

fn picture(edit: impl Fn(&mut Scene, u32, &mut ImageComponent)) -> Option<Vec<u8>> {
    let mut renderer = crate::test_gpu::headless_or_skip(SIZE, SIZE)?;
    let (mut scene, root) = canvas();
    let back = element(&mut scene, root, [0.0, 0.0, 64.0, 64.0]);
    scene.world.image_mut(back).expect("image").color = Vec4::new(0.0, 0.0, 0.0, 1.0);
    let id = element(&mut scene, root, RECT);
    let mut image = ImageComponent {
        texture: Some(disc("disc.png").into()),
        color: Vec4::new(1.0, 0.0, 0.0, 1.0),
        ..Default::default()
    };
    edit(&mut scene, id, &mut image);
    scene.world.set_image(id, Some(image));
    Some(Frames::new(&renderer).frame(&mut renderer, &scene).1)
}

/// Red and green at a point, y up.
fn at(img: &[u8], x: usize, y: usize) -> (u8, u8) {
    let i = ((SIZE as usize - 1 - y) * SIZE as usize + x) * 4;
    (img[i], img[i + 1])
}

#[test]
fn gpu_a_glow_falls_outside_the_outline_and_follows_it() {
    let Some(img) = picture(|_, _, i| i.glow = green(6.0)) else {
        return;
    };
    let (near, far) = (at(&img, 49, 32).1, at(&img, 52, 32).1);
    assert!(near > 100, "just past the disc's edge: {near}");
    assert!(near > far && far > 0, "fading: {near}, {far}");
    assert!(at(&img, 60, 32).1 < 3, "past its size");
    let inside = at(&img, 20, 20).1;
    assert!(inside > 100, "in the rect, past the disc: {inside}");
    let corner = at(&img, 14, 14).1;
    assert!(
        corner < 3,
        "past the rect's corner, far from the disc: {corner}"
    );
    assert_eq!(at(&img, 32, 32), (255, 0), "nothing on the picture");
}

#[test]
fn gpu_an_additive_or_faded_picture_is_not_lit_by_its_own_glow() {
    let additive = picture(|_, _, i| (i.glow, i.blend) = (green(6.0), UiBlend::Additive));
    let faded = picture(|s, id, i| {
        i.glow = green(6.0);
        let alpha = CanvasGroupComponent {
            alpha: 0.5,
            ..Default::default()
        };
        s.world.set_canvas_group(id, Some(alpha));
    });
    let (Some(additive), Some(faded)) = (additive, faded) else {
        return;
    };
    assert_eq!(at(&additive, 32, 32), (255, 0));
    assert_eq!(at(&faded, 32, 32).1, 0);
    let (full, half) = (at(&additive, 49, 32).1, at(&faded, 49, 32).1);
    assert!((full / 2).abs_diff(half) < 4, "the group: {full}, {half}");
}

#[test]
fn gpu_size_zero_or_alpha_zero_draws_what_no_glow_draws() {
    let clear = ShapeGlow {
        color: Vec4::ZERO,
        ..green(6.0)
    };
    let plain = picture(|_, _, _| {});
    assert_eq!(picture(|_, _, i| i.glow = green(0.0)), plain, "size 0");
    assert_eq!(picture(|_, _, i| i.glow = clear), plain, "alpha 0");
}

#[test]
fn gpu_a_shadow_is_the_outline_moved_hard_or_soft() {
    let cast = |blur| {
        picture(move |_, _, i| {
            i.shadow = ShapeShadow {
                offset: Vec2::new(10.0, 0.0),
                blur,
                color: Vec4::new(0.0, 1.0, 0.0, 1.0),
            }
        })
    };
    let (Some(hard), Some(soft)) = (cast(0.0), cast(4.0)) else {
        return;
    };
    assert_eq!(at(&hard, 55, 32).1, 255, "inside the moved disc");
    assert_eq!(at(&hard, 59, 32).1, 0, "outside it");
    assert_eq!(at(&hard, 56, 18).1, 0, "the moved rect's corner");
    let edge = at(&soft, 57, 32).1;
    assert!((90..170).contains(&edge), "half at the edge: {edge}");
    assert!(at(&soft, 59, 32).1 > 0, "soft past it");
}

#[test]
fn gpu_a_glow_follows_the_filled_part_and_stops_at_a_rect_mask() {
    let half = picture(|_, _, i| {
        i.glow = green(6.0);
        (i.image_type, i.fill_method, i.fill_amount) =
            (ImageType::Filled, FillMethod::Horizontal, 0.5);
    });
    let clipped = picture(|s, id, i| {
        i.glow = green(6.0);
        s.world
            .set_rect_mask(id, Some(RectMaskComponent::default()));
    });
    let (Some(half), Some(clipped)) = (half, clipped) else {
        return;
    };
    assert!(at(&half, 33, 32).1 > 100, "past the cut");
    assert_eq!(at(&half, 49, 32).1, 0, "nothing where nothing is drawn");
    assert_eq!(at(&clipped, 49, 32).1, 0, "clipped at the rect");
}
