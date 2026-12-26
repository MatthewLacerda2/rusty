//! Bounds measured on lavapipe.

use glam::{Vec2, Vec4};

use super::gpu_fixture::{at, green, picture};
use rusty_components::{
    CanvasGroupComponent, CanvasRenderMode, FillMethod, ImageType, RectMaskComponent, ShapeGlow,
    ShapeShadow, UiBlend,
};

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

#[test]
fn gpu_a_canvas_in_the_world_glows_too() {
    let on_plane = |size: f32| {
        picture(move |s, id, i| {
            i.glow = green(size);
            let canvas = s.world.parent_id(id).expect("the canvas");
            let mut canvas = s.world.canvas_mut(canvas).expect("canvas");
            canvas.render_mode = CanvasRenderMode::ScreenSpaceCamera;
        })
    };
    let (Some(dark), Some(lit)) = (on_plane(0.0), on_plane(6.0)) else {
        return;
    };
    let (dark, glow) = (at(&dark, 50, 32).1, at(&lit, 50, 32).1);
    assert!(glow > dark + 60, "past the disc: {dark}, {glow}");
}
