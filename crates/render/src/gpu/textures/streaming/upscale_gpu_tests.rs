//! Under TAA upscaling the materials sample with a negative mip bias, at the output's
//! levels: the need is measured there, not at the render scale's height.

use glam::Vec3;

use super::gpu_tests::{boxes, dropped, gradient};
use crate::{RenderView, OFFSCREEN_FORMAT};
use rusty_asset::MapRef;
use rusty_components::CameraComponent;
use rusty_core::settings::render_scale::RenderScale;
use rusty_scene::{Camera, Scene};

const RES: u32 = 128;

/// The box with TAA on its camera, `z` metres off.
fn taa_box(map: &MapRef, z: f32) -> Scene {
    let mut scene = boxes(&[(map, z)]);
    let cam = scene.add_entity("Camera".to_string());
    let camera = CameraComponent {
        taa_active: true,
        ..Default::default()
    };
    scene.world.set_camera(cam, Some(camera));
    scene
}

/// Levels left out once grown back to the need, drawn at `scale`.
fn settled_at(scale: f32, map: &MapRef, scene: &Scene) -> u32 {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return u32::MAX;
    };
    r.stream_textures(true);
    let mut view = RenderView::offscreen(&r.device, OFFSCREEN_FORMAT, RES, RES);
    view.set_render_scale(RenderScale::new(scale));
    view.resize(&r.device, RES, RES);
    let eye = Camera::new(Vec3::ZERO, -90.0, 0.0);
    let mut last = None;
    for _ in 0..200 {
        let out = view.color_target_view().unwrap();
        r.render(&mut view, scene, &eye, &out, false);
        if last.is_none() {
            let most = r.gpu_textures[map].mips.expect("streamed").most;
            r.stream_down(map, most);
        }
        let now = dropped(&r, map);
        if r.streaming.pending() == 0 && last == Some(now) && r.stream_counts().reads > 0 {
            return now;
        }
        last = Some(now);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("streaming never settled");
}

#[test]
fn gpu_taa_upscaling_at_half_scale_keeps_the_levels_the_output_samples() {
    let map = gradient("stream_taau", 256);
    let scene = taa_box(&map, 7.0);
    let native = settled_at(1.0, &map, &scene);
    if native == u32::MAX {
        return;
    }
    let half = settled_at(0.5, &map, &scene);
    eprintln!("[stream] levels left out: native {native}, TAAU at 0.5 {half}");
    assert!(native >= 2, "the box is far enough to stream: {native}");
    assert!(
        half <= native,
        "TAAU at 0.5 left out {half} levels, more than {native} at native: the need was \
         measured at the render scale's height, not the output's the materials sample \
         (`stream_mips`' mip_bias, from `taa::history::sample_bias`)"
    );
}
