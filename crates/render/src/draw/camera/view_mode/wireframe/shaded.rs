use super::fixture::{frame, Frame, RES};
use glam::Quat;
use rusty_scene::create::{create_live_light, default_post_processing, Primitive};
use rusty_scene::Scene;

/// A lit quad; `graded` gives the camera a post volume that exposes it.
fn lit(graded: bool) -> (Scene, u32) {
    let (mut scene, cam) = super::fixture::quad(3.0, 0.1);
    let sun = create_live_light(&mut scene, "Sun", Primitive::DirectionalLight);
    scene.world.transform_mut(sun).unwrap().rotation = Quat::from_rotation_x(-0.6);
    if graded {
        let mut post = default_post_processing();
        post.exposure.fixed_ev = 3.0;
        scene.world.set_post_processing(cam, Some(post));
    }
    (scene, cam)
}

/// Within 2 of 255: the sky's dither moves a texel by one between two frames.
fn near(a: [u8; 3], b: [u8; 3]) -> bool {
    (0..3).all(|k| a[k].abs_diff(b[k]) <= 2)
}

/// Pixels differing farther than 3 from any of `lines`: a few texels beside the quad's
/// corners differ by 5 of 255 between the two modes (a screen-space term a debug view skips).
fn away_from_lines(a: &Frame, b: &Frame, lines: &[(u32, u32)]) -> usize {
    let close = |p: &(u32, u32)| {
        lines
            .iter()
            .any(|l| l.0.abs_diff(p.0) <= 3 && l.1.abs_diff(p.1) <= 3)
    };
    (0..RES * RES)
        .map(|i| (i % RES, i / RES))
        .filter(|p| !close(p) && !near(a.px(p.0, p.1), b.px(p.0, p.1)))
        .count()
}

#[test]
fn gpu_shaded_wireframe_away_from_a_line_is_shaded_without_post_effects() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let (mut graded, cam) = lit(true);
    let (mut plain, plain_cam) = lit(false);
    let over = frame(&mut r, &mut graded, Some(cam), "ShadedWireframe");
    let shaded = frame(&mut r, &mut plain, Some(plain_cam), "Shaded");
    let graded_shaded = frame(&mut r, &mut graded, Some(cam), "Shaded");
    let lines = over.pinks();
    assert!(
        lines.len() > 80,
        "the quad's edges and diagonal: {}",
        lines.len()
    );
    assert_eq!(away_from_lines(&over, &shaded, &lines), 0);
    assert!(
        away_from_lines(&graded_shaded, &shaded, &[]) > 0,
        "the volume would have changed the image, so the test can tell"
    );
}

#[test]
fn gpu_shaded_is_unchanged_after_either_line_mode() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let (mut scene, cam) = lit(true);
    let before = frame(&mut r, &mut scene, Some(cam), "Shaded");
    for mode in ["Wireframe", "ShadedWireframe"] {
        let drawn = frame(&mut r, &mut scene, Some(cam), mode);
        assert!(drawn != before, "{mode} draws something else");
        let after = frame(&mut r, &mut scene, Some(cam), "Shaded");
        assert_eq!(away_from_lines(&after, &before, &[]), 0, "after {mode}");
    }
}
