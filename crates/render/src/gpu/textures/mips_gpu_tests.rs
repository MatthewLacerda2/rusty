use glam::Vec3;

use super::freshness_tests::{emissive_scene, temp_png};
use crate::{readback, RenderView, Renderer, OFFSCREEN_FORMAT};
use rusty_scene::{Camera, Scene};

const SIDE: u32 = 16;

fn frame(renderer: &mut Renderer, scene: &Scene) -> Vec<u8> {
    let mut view = RenderView::offscreen(&renderer.device, OFFSCREEN_FORMAT, SIDE, SIDE);
    let out = view.color_target_view().unwrap();
    let cam = Camera::new(Vec3::new(0.0, 0.0, 12.0), -90.0, 0.0);
    renderer.render(&mut view, scene, &cam, &out, false);
    let texture = view.color_target().unwrap();
    readback::read_texture_rgba8(&renderer.device, &renderer.queue, texture, SIDE, SIDE)
}

#[test]
fn gpu_a_distant_checker_renders_as_its_average() {
    let Some(mut renderer) = crate::test_gpu::headless_or_skip(SIDE, SIDE) else {
        return;
    };
    let scene = emissive_scene(&checker("mip_checker"));
    let px = frame(&mut renderer, &scene);
    for (at, c) in middle(&px) {
        assert!(
            (170..=205).contains(&c),
            "pixel {at:?} is {c}: the base level aliased, no mip was sampled"
        );
    }
}

#[test]
fn gpu_import_settings_choose_the_mips_and_filter_and_follow_a_change() {
    use rusty_asset::sidecar::{set_texture, FilterMode, TextureSettings};
    let Some(mut renderer) = crate::test_gpu::headless_or_skip(SIDE, SIDE) else {
        return;
    };
    let path = checker("mip_checker_point");
    let point = TextureSettings {
        filter_mode: FilterMode::Point,
        generate_mipmaps: false,
        ..TextureSettings::default()
    };
    set_texture(std::path::Path::new(&path), point).unwrap();
    let scene = emissive_scene(&path);
    // Point-sampled: black (up to ~60 on lavapipe, where texel edges blend) or white.
    for (at, c) in middle(&frame(&mut renderer, &scene)) {
        assert!(
            !(100..=230).contains(&c),
            "pixel {at:?} is {c}: filtered or a mip was sampled"
        );
    }
    set_texture(std::path::Path::new(&path), TextureSettings::default()).unwrap();
    for (at, c) in middle(&frame(&mut renderer, &scene)) {
        assert!(
            (170..=205).contains(&c),
            "pixel {at:?} is {c}: not re-uploaded"
        );
    }
}

fn checker(name: &str) -> String {
    let path = temp_png(name);
    image::RgbaImage::from_fn(1024, 1024, |x, y| match (x / 8 + y / 8) % 2 {
        0 => image::Rgba([0, 0, 0, 255]),
        _ => image::Rgba([255, 255, 255, 255]),
    })
    .save(&path)
    .unwrap();
    path
}

fn middle(px: &[u8]) -> impl Iterator<Item = ((u32, u32), u8)> + '_ {
    let at = (6..10).flat_map(|y| (6..10).map(move |x| (x, y)));
    at.flat_map(move |(x, y)| {
        let i = ((y * SIDE + x) * 4) as usize;
        px[i..i + 3].iter().map(move |&c| ((x, y), c))
    })
}
