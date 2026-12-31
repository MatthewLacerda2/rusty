use super::*;
use rusty_test_support::panorama::fixture;

fn drawn(scene: &Scene) -> Vec<(String, f32)> {
    let skies = scene.drawn_skies().into_iter();
    skies.map(|(s, w)| (s.path, w)).collect()
}

fn sky(path: &str, weight: f32) -> (String, f32) {
    (path.to_string(), weight)
}

/// Fading from `a` to `b` over 1 s, half of it gone.
fn halfway() -> Scene {
    let mut scene = Scene::new();
    scene.skybox_path = "a".into();
    scene.begin_sky_fade("b", 1.0);
    scene.sky_loaded(true);
    scene.tick_sky_fade(0.5);
    scene
}

#[test]
fn the_old_sky_stays_until_the_new_one_is_read_then_they_trade_places() {
    let mut scene = Scene::new();
    scene.skybox_path = "a".into();
    scene.begin_sky_fade("b", 2.0);
    scene.tick_sky_fade(5.0);
    assert_eq!(drawn(&scene), [sky("a", 1.0)], "not read yet");
    assert_eq!(scene.skybox_path, "b", "the scene's from the call on");
    assert_eq!(scene.coming_sky(), Some("b"));
    scene.sky_loaded(true);
    assert_eq!(drawn(&scene), [sky("a", 1.0), sky("b", 0.0)]);
    scene.tick_sky_fade(0.5);
    assert_eq!(drawn(&scene), [sky("a", 0.75), sky("b", 0.25)]);
    scene.tick_sky_fade(0.0);
    assert!(scene.sky_fades(), "a paused game holds it");
    scene.tick_sky_fade(1.5);
    assert!(!scene.sky_fades());
    assert_eq!(drawn(&scene), [sky("b", 1.0)]);
}

#[test]
fn a_call_during_a_fade_starts_from_what_is_drawn() {
    let mut scene = halfway();
    scene.begin_sky_fade("c", 1.0);
    scene.tick_sky_fade(0.25);
    let before = [sky("a", 0.25), sky("b", 0.75)];
    assert_eq!(drawn(&scene), before, "the first goes on while `c` is read");
    scene.sky_loaded(true);
    let [a, b] = before;
    assert_eq!(drawn(&scene), [a, b, sky("c", 0.0)], "no jump");
    scene.tick_sky_fade(0.5);
    let half = [sky("a", 0.125), sky("b", 0.375), sky("c", 0.5)];
    assert_eq!(drawn(&scene), half);
}

#[test]
fn the_same_path_starts_no_new_fade() {
    let mut scene = halfway();
    scene.begin_sky_fade("b", 9.0);
    assert_eq!(scene.coming_sky(), None);
    assert_eq!(drawn(&scene), [sky("a", 0.5), sky("b", 0.5)]);
    scene.end_sky_fade();
    scene.begin_sky_fade("b", 1.0);
    assert!(!scene.sky_fades(), "nor at rest");
}

#[test]
fn an_image_that_cannot_be_read_leaves_the_old_sky_and_can_be_asked_again() {
    let mut scene = halfway();
    scene.begin_sky_fade("gone", 1.0);
    scene.sky_loaded(false);
    assert_eq!(drawn(&scene), [sky("a", 0.5), sky("b", 0.5)]);
    scene.tick_sky_fade(9.0);
    assert_eq!(drawn(&scene), [sky("b", 1.0)], "the fade under it ends");
    assert_eq!(scene.coming_sky(), None);
    scene.begin_sky_fade("gone", 1.0);
    assert_eq!(
        scene.coming_sky(),
        Some("gone"),
        "the file may be there now"
    );
}

#[test]
fn each_sky_keeps_its_own_look() {
    let mut scene = Scene::new();
    scene.skybox_path = "a".into();
    scene.skybox.exposure = 3.0;
    scene.begin_sky_fade("b", 1.0);
    scene.skybox.exposure = 0.5;
    scene.sky_loaded(true);
    scene.tick_sky_fade(0.5);
    let looks: Vec<f32> = (scene.drawn_skies().iter())
        .map(|(s, _)| s.look.exposure)
        .collect();
    assert_eq!(looks, [3.0, 0.5]);
}

#[test]
fn many_calls_draw_a_bounded_number_of_skies() {
    let mut scene = halfway();
    for i in 0..10 {
        scene.begin_sky_fade(&i.to_string(), 1.0);
        scene.sky_loaded(true);
        scene.tick_sky_fade(0.5);
        let skies = scene.drawn_skies();
        let sum: f32 = skies.iter().map(|(_, w)| w).sum();
        assert!(skies.len() <= MOST_SKIES, "{}", skies.len());
        assert!((sum - 1.0).abs() < 1e-5, "{sum}");
    }
}

#[test]
fn halfway_the_ambient_lies_between_the_two_skies() {
    let red = fixture("fade_red.png", [200, 20, 20], [90, 10, 10], 0);
    let blue = fixture("fade_blue.png", [20, 20, 200], [10, 10, 90], 0);
    let mut scene = Scene::new();
    let light = |s: &Scene| s.drawn_ambient().skybox.expect("the sky lights").coeffs[0];
    scene.skybox_path = red;
    scene.skybox.exposure = 2.0;
    let old = light(&scene);
    scene.begin_sky_fade(&blue, 1.0);
    scene.skybox.exposure = 1.0;
    assert_eq!(light(&scene), old, "until the image is read");
    scene.sky_loaded(true);
    scene.tick_sky_fade(0.5);
    let half = light(&scene);
    scene.tick_sky_fade(0.5);
    let new = light(&scene);
    for c in 0..3 {
        let want = 0.5 * (old[c] + new[c]);
        assert!((half[c] - want).abs() < 1e-5, "{old:?} {half:?} {new:?}");
    }
    assert!(old[0] > half[0] && half[0] > new[0]);
}
