//! Off, nothing of it exists.

use super::*;
use crate::rays::limit_for_tests;

fn holds(view: &RenderView) -> bool {
    view.post_fx.targets.get::<SurfaceCache>().is_some()
}

#[test]
fn gpu_off_draws_the_frame_it_drew_before_and_holds_nothing() {
    let Some(mut r) = renderer() else {
        return;
    };
    let mut scene = walled().0;
    let mut view = ssil::view(&r);
    let cam = ssil::eye(0.0);
    let mut shots = Vec::new();
    for on in [false, true, false] {
        switch(&mut scene, on);
        // The first frame on is the ambient's still.
        frames(&mut r, &mut view, &scene, &cam, 8);
        shots.push(ssil::draw(&mut r, &mut view, &scene, &cam));
        assert_eq!(holds(&view), on);
        assert_eq!(r.ray_shade.traces() || r.holds_ray_shade(), on);
        assert_eq!(r.frame_counters.surface_cache_bytes > 0, on);
        assert_eq!(r.frame_counters.history_passes > 0, on);
    }
    assert!(shots[1] != shots[0], "on, it lights the floor");
    assert!(shots[2] == shots[0], "off again, a pixel changed");
}

#[test]
fn gpu_a_refused_tree_leaves_it_off_and_a_new_scene_starts_it_over() {
    let Some(mut r) = renderer() else {
        return;
    };
    let scene = walled().0;
    let mut view = ssil::view(&r);
    limit_for_tests(Some(64));
    frames(&mut r, &mut view, &scene, &above(), 2);
    limit_for_tests(None);
    assert!(!holds(&view), "no tree to trace");
    let scene = walled().0;
    frames(&mut r, &mut view, &scene, &above(), 3);
    let frame = |v: &RenderView| v.post_fx.targets.get::<SurfaceCache>().unwrap().frame;
    assert_eq!(frame(&view), 3);
    frames(&mut r, &mut view, &walled().0, &above(), 1);
    assert_eq!(frame(&view), 1, "another scene's patches are gone");
}
