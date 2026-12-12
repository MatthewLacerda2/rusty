use glam::{Mat4, Vec3};

use super::tests::one;
use super::{HistoryKey, MotionHistory};
use rusty_scene::Scene;

fn at(x: f32) -> Mat4 {
    Mat4::from_translation(Vec3::X * x)
}

#[test]
fn play_and_stop_are_cuts_though_the_scene_keeps_its_id() {
    let (mut scene, mut h) = (Scene::new(), MotionHistory::default());
    let mut frame = |scene: &Scene, cam: f32| {
        let prev = h.begin(HistoryKey::new(scene, Some(1)), &one(at(cam)));
        let had_pose = h.pose((7, 7)).is_some();
        h.record((7, 7), at(cam), &[]);
        h.end();
        (prev, had_pose)
    };
    frame(&scene, 1.0);
    assert_eq!(frame(&scene, 2.0), (vec![at(1.0)], true), "an edit frame");
    scene.set_playing(true);
    assert_eq!(frame(&scene, 3.0), (vec![at(3.0)], false), "Play is a cut");
    assert_eq!(frame(&scene, 4.0), (vec![at(3.0)], true));
    scene.set_playing(false);
    assert_eq!(frame(&scene, 5.0), (vec![at(5.0)], false), "Stop is a cut");
}

#[test]
fn a_camera_swapped_in_at_the_same_place_has_no_last_frame() {
    let (k, mut h) = (
        super::tests::key(Scene::new().id(), Some(1)),
        MotionHistory::default(),
    );
    h.begin(k, &[(Some(1), at(1.0)), (Some(2), at(10.0))]);
    h.end();
    let prev = h.begin(k, &[(Some(1), at(2.0)), (Some(3), at(30.0))]);
    assert_eq!(
        prev,
        [at(1.0), at(30.0)],
        "camera 3 never saw camera 2's matrix"
    );
    h.end();
    let prev = h.begin(k, &[(Some(1), at(3.0)), (Some(3), at(31.0))]);
    assert_eq!(prev, [at(2.0), at(30.0)]);
}

#[test]
fn game_time_is_last_frames_and_a_cut_forgets_it() {
    let (k, mut h) = (
        super::tests::key(Scene::new().id(), Some(1)),
        MotionHistory::default(),
    );
    let mut frame = |key, now: f32| {
        h.begin(key, &one(at(0.0)));
        let prev = h.game_time(now);
        h.end();
        prev
    };
    assert_eq!(frame(k, 2.5), 2.5, "no last frame: this frame's time");
    assert_eq!(frame(k, 3.25), 2.5);
    assert_eq!(frame(k, 4.0), 3.25);
    let cut = super::tests::key(Scene::new().id(), Some(1));
    assert_eq!(frame(cut, 7.0), 7.0, "a new scene is a cut");
    assert_eq!(frame(cut, 7.5), 7.0);
}

#[test]
fn reset_is_a_cut_under_the_same_key() {
    let (k, mut mv) = (
        super::tests::key(Scene::new().id(), Some(1)),
        super::MotionVectors::default(),
    );
    mv.history.begin(k, &one(at(1.0)));
    mv.history.record((7, 7), at(1.0), &[]);
    mv.history.end();
    mv.reset();
    let prev = mv.history.begin(k, &one(at(2.0)));
    assert_eq!(prev, [at(2.0)], "the camera kept last frame's matrix");
    assert!(
        mv.history.pose((7, 7)).is_none(),
        "the entity kept its pose"
    );
}

#[test]
fn cut_names_every_frame_with_no_last_frame() {
    let (scene, mut h) = (Scene::new(), MotionHistory::default());
    let cut = |h: &mut MotionHistory, key| {
        h.begin(key, &one(at(0.0)));
        h.end();
        h.cut()
    };
    let k = super::tests::key(scene.id(), Some(1));
    assert!(cut(&mut h, k), "the view's first frame");
    assert!(!cut(&mut h, k), "the next frame of the same stack");
    assert!(
        cut(&mut h, super::tests::key(Scene::new().id(), Some(1))),
        "a scene load"
    );
    let other = super::tests::key(scene.id(), Some(2));
    assert!(cut(&mut h, other), "a camera switch");
    assert!(!cut(&mut h, other));
    let play = HistoryKey {
        playing: true,
        ..other
    };
    assert!(cut(&mut h, play), "Play");
    let mut cuts = rusty_scene::camera::HistoryCuts::default();
    cuts.cut(Some(2));
    let reset = HistoryKey {
        cuts: cuts.of(Some(2)),
        ..play
    };
    assert!(cut(&mut h, reset), "Camera.ResetHistory (#2003)");
    assert!(!cut(&mut h, reset));
    h.clear();
    assert!(cut(&mut h, play), "a reset (a resize)");
    assert!(!cut(&mut h, play));
}

#[test]
fn a_floating_origin_shift_continues_the_history_moved_with_the_world() {
    let (mut scene, mut h) = (Scene::new(), MotionHistory::default());
    scene.set_playing(true);
    let view = |cam: f32| at(-cam);
    h.begin(HistoryKey::new(&scene, Some(1)), &one(view(5000.0)));
    h.record((7, 7), at(5000.0), &[]);
    h.end();
    let by = scene.shift_origin(glam::IVec3::new(4, 0, 0)).x;
    // The camera moved 1 m; the still object is where it was, in shifted space.
    let prev = h.begin(HistoryKey::new(&scene, Some(1)), &one(view(5001.0 + by)));
    assert_eq!(
        prev,
        vec![view(5000.0 + by)],
        "last frame's view, moved with the World"
    );
    assert_eq!(
        h.pose((7, 7)).map(|p| p.0),
        Some(at(5000.0 + by)),
        "no motion: no streak"
    );
}
