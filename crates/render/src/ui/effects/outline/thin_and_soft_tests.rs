//! Bounds measured on lavapipe.

use glam::Vec2;

use super::gpu_fixture::{at, green, picture};
use super::{plan, taps, MAX_TAPS};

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

/// A white picture `side` texels wide; `alpha` takes a point from -1 to 1 on both axes.
fn drawn(name: &str, side: u32, alpha: impl Fn(Vec2) -> f32) -> String {
    let path = rusty_test_support::temp::dir().join(name);
    let image = image::RgbaImage::from_fn(side, side, |x, y| {
        let p = (Vec2::new(x as f32, y as f32) + 0.5) / side as f32 * 2.0 - 1.0;
        let alpha = alpha(p).clamp(0.0, 1.0) * 255.0;
        image::Rgba([255, 255, 255, alpha.round() as u8])
    });
    image.save(&path).expect("write the picture");
    path.to_string_lossy().into_owned()
}

/// A square `width` units wide, its centre at 32.
fn wide(path: &str, width: f32, size: f32) -> Option<Vec<u8>> {
    picture(|s, id, i| {
        (i.texture, i.glow) = (Some(path.into()), green(size));
        let mut rt = s.world.rect_transform_mut(id).expect("rect");
        rt.anchored_position = Vec2::splat(32.0 - width * 0.5);
        rt.size_delta = Vec2::splat(width);
    })
}

/// What a picture that is red alone lets through: one less its alpha.
fn through((red, _): (u8, u8)) -> f32 {
    1.0 - f32::from(red) / 255.0
}

/// How much of the glow is drawn behind the picture.
fn behind((red, lit): (u8, u8)) -> f32 {
    f32::from(lit) / f32::from(255 - red)
}

#[test]
fn gpu_a_soft_edge_has_the_glow_behind_it_whatever_its_width_and_resolution() {
    for feather in [0.3, 0.6, 0.9] {
        for (side, size) in [(64, 6.0), (256, 6.0), (512, 6.0), (256, 3.0), (256, 14.0)] {
            let soft = |p: Vec2| (1.0 - p.length()) / feather;
            let path = drawn(&format!("soft_{side}_{feather}.png"), side, soft);
            let Some(img) = wide(&path, 60.0, size) else {
                return;
            };
            let case = format!("feather {feather}, {side} px, glow {size}");
            assert!(at(&img, 32, 32).1 < 3, "{case}: its core");
            for alpha in [0.55, 0.45, 0.35] {
                let x = 32.0 + 30.0 * (1.0 - alpha * feather);
                let edge = at(&img, x as usize, 32);
                let over = behind(edge) - through(edge);
                assert!(
                    (-0.25..0.2).contains(&over),
                    "{case}, alpha {alpha}: {over}"
                );
            }
        }
    }
}

#[test]
fn gpu_a_soft_line_on_a_large_picture_has_the_glow_behind_it() {
    let line = |p: Vec2| 1.0 - p.y.abs() * 512.0 / 8.0;
    let Some(img) = wide(&drawn("line.png", 1024, line), 1024.0, 16.0) else {
        return;
    };
    for y in [33, 34, 36] {
        let edge = at(&img, 32, y);
        let over = behind(edge) - through(edge);
        assert!(over.abs() < 0.16, "{y}: {over}");
    }
}

#[test]
fn gpu_a_see_through_picture_shows_its_glow_by_as_much_as_it_lets_through() {
    for alpha in [0.25, 0.5, 0.75] {
        let path = drawn(&format!("panel_{alpha}.png"), 64, |_| alpha);
        let Some(img) = wide(&path, 32.0, 6.0) else {
            return;
        };
        let (share, full) = (behind(at(&img, 32, 32)), (alpha * 2.0).min(1.0));
        let wanted = full * (1.0 - alpha);
        assert!((share - wanted).abs() < 0.03, "{alpha}: {share}, {wanted}");
    }
}

#[test]
fn gpu_a_wide_glow_leaves_no_dark_rim_round_a_hard_edge() {
    let Some(img) = picture(|_, _, i| i.glow = green(60.0)) else {
        return;
    };
    let lit = [49, 50, 51, 52, 54].map(|x| at(&img, x, 32).1);
    assert!(lit.is_sorted_by(|a, b| a >= b), "{lit:?}");
}
