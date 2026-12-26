//! Bounds measured on lavapipe.

use glam::Vec2;

use super::gpu_fixture::{at, green, picture};
use super::{plan, taps, MAX_TAPS};
use crate::ui::effects::gpu_fixture::texture_file;

#[test]
fn a_tap_falls_in_a_part_one_unit_thick_and_in_a_thinner_picture() {
    let whole = [(Vec2::ZERO, Vec2::ZERO), (Vec2::ONE, Vec2::ONE)];
    for (size, reach) in [
        ([200.0, 100.0], 40.0),
        ([200.0, 1.0], 20.0),
        ([0.2, 90.0], 9.0),
    ] {
        let size = Vec2::from(size);
        let texels = plan(size, reach).expect("a plan").texels;
        let between = 1.0 / (texels * taps(&whole, size, texels) as f32);
        assert!(between < size.min_element().min(1.0), "{size}: {between}");
    }
    let sliver = [(Vec2::ZERO, Vec2::ZERO), (Vec2::new(0.001, 1.0), Vec2::ONE)];
    let size = Vec2::splat(200.0);
    assert!(
        taps(&sliver, size, 1.0) > taps(&whole, size, 1.0),
        "a bar nearly empty"
    );
    assert_eq!(taps(&sliver, Vec2::splat(1e-6), 1e-6), MAX_TAPS);
}

#[test]
fn gpu_a_thin_picture_glows_however_wide_the_glow() {
    let thin = |height: f32, size: f32| {
        picture(move |s, id, i| {
            (i.texture, i.glow) = (None, green(size));
            let mut rt = s.world.rect_transform_mut(id).expect("rect");
            (rt.anchored_position, rt.size_delta) = (Vec2::new(2.0, 32.0), Vec2::new(60.0, height));
        })
    };
    for (height, size) in [(1.0, 20.0), (2.0, 40.0), (3.0, 60.0), (0.5, 10.0)] {
        let Some(img) = thin(height, size) else {
            return;
        };
        let lit = at(&img, 32, 37).1;
        assert!(lit > 4, "{height} units thick, glow {size}: {lit}");
    }
}

#[test]
fn gpu_a_see_through_picture_is_not_filled_by_its_own_glow() {
    for alpha in [38, 128, 178] {
        let path = texture_file(&format!("glass_{alpha}.png"), [255, 255, 255, alpha]);
        let glass =
            picture(|_, _, i| (i.texture, i.glow) = (Some(path.as_str().into()), green(6.0)));
        let Some(img) = glass else {
            return;
        };
        assert!(at(&img, 32, 32).1 < 3, "{alpha}: {:?}", at(&img, 32, 32));
        assert!(at(&img, 20, 32).1 < 3, "{alpha}: {:?}", at(&img, 20, 32));
        assert!(at(&img, 49, 32).1 > 20, "{alpha}: {:?}", at(&img, 49, 32));
    }
}

#[test]
fn gpu_a_soft_edged_picture_glows_through_its_edge() {
    let path = rusty_test_support::temp::dir().join("soft.png");
    let soft = image::RgbaImage::from_fn(64, 64, |x, y| {
        let from = Vec2::new(x as f32 - 31.5, y as f32 - 31.5).length();
        let alpha = ((32.0 - from) / 20.0).clamp(0.0, 1.0);
        image::Rgba([255, 255, 255, (alpha * 255.0) as u8])
    });
    soft.save(&path).expect("write the picture");
    let path = path.to_string_lossy().into_owned();
    let Some(img) = picture(|_, _, i| {
        (i.texture, i.glow) = (Some(path.as_str().into()), green(6.0));
    }) else {
        return;
    };
    assert!(at(&img, 32, 32).1 < 3, "its core: {:?}", at(&img, 32, 32));
    let edge = at(&img, 45, 32);
    assert!(edge.1 > 60, "a quarter opaque: {edge:?}");
}
