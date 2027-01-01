//! Changes few rays tell of, and what rest does to a still view's light.

use super::super::change::held;
use super::*;

/// The floor by the wall, all told.
fn lit(r: &Renderer, view: &RenderView) -> f32 {
    let all = held(r, view, LIT);
    all.iter().map(|(_, l)| l.element_sum()).sum()
}

/// From rest, the frames until half of a `change` shows on the floor.
fn half_way(r: &mut Renderer, mut scene: Scene, change: impl Fn(&mut Scene)) -> u32 {
    let mut view = ssil::view(r);
    let mut mean = |scene: &Scene, view: &mut RenderView, n: u32| {
        frames(r, view, scene, &above(), n);
        lit(r, view)
    };
    mean(&scene, &mut view, 560);
    let was = [8; 8]
        .map(|n| mean(&scene, &mut view, n))
        .iter()
        .sum::<f32>()
        / 8.0;
    change(&mut scene);
    let after: Vec<f32> = (0..100).map(|_| mean(&scene, &mut view, 4)).collect();
    mean(&scene, &mut view, 600);
    let end = [8; 8]
        .map(|n| mean(&scene, &mut view, n))
        .iter()
        .sum::<f32>()
        / 8.0;
    let half = after.iter().position(|l| (l - was) / (end - was) > 0.5);
    let half = half.map_or(u32::MAX, |i| 4 * (i as u32 + 1));
    eprintln!("[surface cache] {was} to {end}: half way in {half} frames");
    half
}

/// A lamp by the wall, in the dark: few of a patch's rays meet the spot it lights.
fn spotted() -> Scene {
    let (mut scene, sun) = walled();
    scene.world.set_light(sun, None);
    scene.ambient_color = Vec3::splat(0.01);
    let spot = ssil::lamp(&mut scene, Vec3::new(1.5, 2.4, -5.65), 0.0);
    scene.world.light_mut(spot).unwrap().range = 1.0;
    scene
}

fn set(scene: &mut Scene, name: &str, intensity: impl Fn(f32) -> f32) {
    let id = scene.find_entity_by_name(name).unwrap();
    let mut light = scene.world.light_mut(id).unwrap();
    light.intensity = intensity(light.intensity);
}

/// The limit is what patches that never rest take (lavapipe).
#[test]
fn gpu_a_small_spot_that_lights_up_in_the_dark_is_followed_as_fast_from_rest() {
    let Some(mut r) = renderer() else {
        return;
    };
    let half = half_way(&mut r, spotted(), |scene| set(scene, "Lamp", |_| 3.0));
    assert!(half <= 184, "{half} frames");
}

/// By less than a patch not at rest heeds at once; its limit, as above.
#[test]
fn gpu_a_light_dimmed_a_little_is_followed_as_fast_from_rest() {
    let Some(mut r) = renderer() else {
        return;
    };
    let half = half_way(&mut r, walled().0, |scene| set(scene, "Sun", |i| 0.92 * i));
    assert!(half <= 188, "{half} frames");
}

/// Of a still floor's patches: the mean, and as shares of their own (RMS) how far one strays and
/// goes in 12 frames.
fn strays(r: &mut Renderer, rest: Option<u32>) -> [f32; 3] {
    let was = RESTS.get();
    RESTS.set(rest.unwrap_or(was));
    let scene = room(true, WHITE);
    let ground = (Vec3::new(-3.0, 0.0, -6.0), Vec3::new(3.0, 0.1, 0.0));
    let mut view = ssil::view(r);
    frames(r, &mut view, &scene, &ssil::eye(0.0), AT_REST);
    let looks = [(); 60].map(|_| {
        frames(r, &mut view, &scene, &ssil::eye(0.0), 12);
        let all = held(r, &view, ground);
        all.iter().map(|(_, l)| l.element_sum()).collect::<Vec<_>>()
    });
    RESTS.set(was);
    let n = looks[0].len();
    assert!(n > 40 && looks.iter().all(|l| l.len() == n), "{n} patches");
    let mut all = [0.0; 3];
    for i in 0..n {
        let mean = looks.iter().map(|l| l[i]).sum::<f32>() / 60.0;
        let off = |by: f32| (by / mean).powi(2) / 60.0;
        all[0] += mean;
        all[1] += looks.iter().map(|l| off(l[i] - mean)).sum::<f32>();
        all[2] += (looks.windows(2).map(|w| off(w[1][i] - w[0][i]))).sum::<f32>();
    }
    let [mean, stray, step] = all.map(|a| a / n as f32);
    [mean, stray.sqrt(), step.sqrt()]
}

#[test]
fn gpu_a_still_view_at_rest_holds_the_same_light_and_shimmers_no_more() {
    let Some(mut r) = renderer() else {
        return;
    };
    let [full, rested] = [Some(1), None].map(|rest| strays(&mut r, rest));
    eprintln!("[surface cache] never at rest {full:?}, at rest {rested:?}");
    let off = (rested[0] / full[0] - 1.0).abs();
    assert!(off < full[1], "{off} off");
    assert!(rested[1] < 1.1 * full[1] && rested[2] < 1.1 * full[2]);
}
