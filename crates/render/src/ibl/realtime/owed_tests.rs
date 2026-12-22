//! What an editor at rest is still owed.

use super::mode_tests::{draw, realtime, shown, uncompressed};
use crate::Renderer;
use rusty_scene::{RefreshMode, Scene, TimeSlicing};

/// An `AllFacesAtOnce` probe: 9 frames an update.
fn sliced(mode: RefreshMode) -> Scene {
    let mut scene = realtime(mode);
    scene
        .reflection_probes
        .edit(0, |p| p.time_slicing = TimeSlicing::AllFacesAtOnce);
    scene
}

/// Frames an editor draws before it may sleep.
fn until_asleep(r: &mut Renderer, scene: &Scene) -> usize {
    r.quality.realtime_reflection_probes.faces_per_frame = 7;
    (1..60)
        .find(|_| {
            draw(r, scene);
            !r.take_realtime_probes_owed()
        })
        .expect("it sleeps")
}

#[test]
fn gpu_an_on_awake_update_is_owed_until_it_shows() {
    let Some(mut r) = uncompressed() else {
        return;
    };
    let scene = sliced(RefreshMode::OnAwake);
    assert_eq!(until_asleep(&mut r, &scene), 9);
    assert!(shown(&r, 0).is_some());
    r.mark_realtime_probes();
    assert_eq!(until_asleep(&mut r, &scene), 1, "nothing is due again");
}

#[test]
fn gpu_an_every_frame_probe_is_owed_one_whole_update_after_activity() {
    let Some(mut r) = uncompressed() else {
        return;
    };
    let scene = sliced(RefreshMode::EveryFrame);
    assert_eq!(until_asleep(&mut r, &scene), 9);
    (0..4).for_each(|_| draw(&mut r, &scene));
    r.mark_realtime_probes();
    // 5 to end the update under way, then 9 for one begun after the activity.
    assert_eq!(until_asleep(&mut r, &scene), 14);
}

#[test]
fn gpu_a_budget_that_renders_nothing_owes_nothing() {
    let Some(mut r) = uncompressed() else {
        return;
    };
    let scene = sliced(RefreshMode::EveryFrame);
    r.quality.realtime_reflection_probes.active = false;
    draw(&mut r, &scene);
    assert!(!r.take_realtime_probes_owed());
}
