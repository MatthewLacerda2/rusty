//! A room long dark, lit again.

use super::*;

/// What `minutes` in the dark leave of a mean that takes a 256th anew each frame, and nothing of
/// the short ones.
fn fade(r: &Renderer, view: &RenderView, minutes: f32) {
    let left = (-minutes * 3600.0 / 256.0).exp();
    let mut held = slots(r, view);
    for p in held.iter_mut().filter(|p| p.blended > 0) {
        for l in p.bounce.iter_mut().chain(&mut p.light).flatten() {
            *l *= left;
        }
        p.recent = [[0.0; 4]; 3];
        (p.variance[0], p.variance[1], p.variance[2]) = (0.0, 0.0, 0.0);
        (p.bounce_recent, p.bounce_variance, p.moved) = (0.0, 0.0, [0.0; 4]);
        p.bounce_frames = 1024.0;
    }
    let cache = view.post_fx.targets.get::<SurfaceCache>().expect("runs");
    r.queue
        .write_buffer(&cache.patches, 0, bytemuck::cast_slice(&held));
}

#[test]
fn gpu_a_room_dark_for_minutes_is_lit_again_with_no_nan() {
    let Some(mut r) = renderer() else {
        return;
    };
    let cam = Camera::new(Vec3::new(1.5, 1.5, 1.5), -135.0, -10.0);
    let mut scene = closed(0.0, Vec3::new(4.0, 3.0, 4.0), [0.5; 3]);
    let lamp = ssil::lamp(&mut scene, Vec3::new(0.0, 1.5, 0.0), 1.0);
    let light = scene.world.light(lamp).unwrap().clone();
    let mut view = ssil::view(&r);
    frames(&mut r, &mut view, &scene, &cam, 2 * SETTLED);
    let before = everywhere(&r, &view);
    for minutes in [3.0, 4.0, 5.0, 8.0] {
        scene.world.set_light(lamp, None);
        frames(&mut r, &mut view, &scene, &cam, 60);
        fade(&r, &view, minutes);
        frames(&mut r, &mut view, &scene, &cam, 1);
        scene.world.set_light(lamp, Some(light.clone()));
        frames(&mut r, &mut view, &scene, &cam, SETTLED);
        let held = slots(&r, &view);
        let whole = |p: &&Patch| {
            let kept = [p.bounce_recent, p.bounce_variance, p.bounce_frames];
            p.irradiance().is_finite()
                && kept
                    .iter()
                    .chain(p.bounce.iter().flatten())
                    .all(|v| v.is_finite())
        };
        let lost = held.len() - held.iter().filter(whole).count();
        let after = everywhere(&r, &view);
        eprintln!(
            "[surface cache] {minutes} minutes dark: {before} before, {after} after, {lost} lost"
        );
        assert_eq!(lost, 0, "{minutes} minutes: patches no longer finite");
        assert!(
            (after / before - 1.0).abs() < 0.1,
            "{minutes} minutes: {after} of {before}"
        );
    }
}
