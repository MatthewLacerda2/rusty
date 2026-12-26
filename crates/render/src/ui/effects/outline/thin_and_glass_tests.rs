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

/// 60 units wide, its centre at 32.
fn wide(path: &str, size: f32) -> Option<Vec<u8>> {
    picture(|s, id, i| {
        (i.texture, i.glow) = (Some(path.into()), green(size));
        let mut rt = s.world.rect_transform_mut(id).expect("rect");
        (rt.anchored_position, rt.size_delta) = (Vec2::splat(2.0), Vec2::splat(60.0));
    })
}

#[test]
fn gpu_a_soft_edge_has_the_glow_behind_it_whatever_its_width_and_resolution() {
    for feather in [0.3, 0.6, 0.9] {
        for (side, size) in [(64, 6.0), (256, 6.0), (512, 6.0), (256, 3.0), (256, 14.0)] {
            let soft = |p: Vec2| (1.0 - p.length()) / feather;
            let path = drawn(&format!("soft_{side}_{feather}.png"), side, soft);
            let Some(img) = wide(&path, size) else {
                return;
            };
            let case = format!("feather {feather}, {side} px, glow {size}");
            assert!(at(&img, 32, 32).1 < 3, "{case}: its core");
            for alpha in [0.55, 0.45, 0.35] {
                let x = 32.0 + 30.0 * (1.0 - alpha * feather);
                let (red, lit) = at(&img, x as usize, 32);
                let behind = f32::from(lit) / f32::from(255 - red);
                assert!(behind > 0.6, "{case}, alpha {alpha}: {behind}");
            }
        }
    }
}

#[test]
fn gpu_glass_in_an_opaque_frame_is_clear_up_to_the_frame() {
    let framed = |p: Vec2| match p.abs().max_element() {
        far if far > 0.8 => 0.0,
        far if far > 0.6 => 1.0,
        _ => 0.5,
    };
    let Some(img) = wide(&drawn("framed.png", 256, framed), 6.0) else {
        return;
    };
    for x in [32, 40, 46, 48] {
        assert!(at(&img, x, 32).1 < 20, "{x}: {:?}", at(&img, x, 32));
    }
    assert!(at(&img, 57, 32).1 > 60, "its halo: {:?}", at(&img, 57, 32));
}

#[test]
fn gpu_a_grain_in_glass_lets_no_glow_through() {
    let grain = |p: Vec2| {
        let texel = ((p + 1.0) * 128.0).as_uvec2();
        let level = (texel.x * 7919 + texel.y * 104_729) % 97 % 5;
        (126.0 + level as f32) / 255.0
    };
    let Some(img) = wide(&drawn("grain.png", 256, grain), 6.0) else {
        return;
    };
    let lit = (10..54).flat_map(|y| (10..54).map(move |x| (x, y)));
    let most = lit.map(|(x, y)| at(&img, x, y).1).max();
    assert!(most < Some(8), "{most:?}");
}
