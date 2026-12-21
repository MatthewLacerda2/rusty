//! The ID and depth targets live only while a view is in one of the two modes.

use super::fixture::{quad, RES};
use crate::{RenderView, OFFSCREEN_FORMAT};
use glam::Vec3;
use rusty_scene::view_mode::ViewMode;
use rusty_scene::Camera;

#[test]
fn gpu_the_targets_are_dropped_on_the_first_frame_out_of_the_mode() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    if !r.wireframe.supported {
        return;
    }
    let (mut scene, cam) = quad(3.0, 0.1);
    let mut view = RenderView::offscreen(&r.device, OFFSCREEN_FORMAT, RES, RES);
    let out = view.color_target_view().unwrap();
    let eye = Camera::new(Vec3::ZERO, -90.0, 0.0);
    for (mode, held) in [
        (ViewMode::WIREFRAME, true),
        (ViewMode::SHADED_WIREFRAME, true),
        (ViewMode::SHADED, false),
    ] {
        scene.cameras.view_modes.set(Some(cam), mode);
        r.render(&mut view, &mut scene, &eye, &out, false);
        assert_eq!(view.wireframe.is_some(), held, "{}", mode.name());
    }
}
