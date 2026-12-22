use glam::Vec3;

use super::{listed, ProbeMode, ReflectionProbeSet, RefreshMode, TimeSlicing};

fn two() -> ReflectionProbeSet {
    let mut set = ReflectionProbeSet::new();
    for x in [0.0, 5.0] {
        let i = set.add(Vec3::X * x, Vec3::ONE);
        set.edit(i, |p| p.mode = ProbeMode::Realtime);
    }
    set
}

#[test]
fn names_read_in_any_case_and_an_unknown_one_lists_them() {
    assert_eq!(ProbeMode::named("realtime"), Some(ProbeMode::Realtime));
    assert_eq!(
        RefreshMode::named("VIASCRIPTING"),
        Some(RefreshMode::ViaScripting)
    );
    assert_eq!(RefreshMode::named("Sometimes"), None);
    assert_eq!(listed(&ProbeMode::ALL), "\"Baked\" or \"Realtime\"");
    let all = listed(&RefreshMode::ALL);
    assert_eq!(all, "\"OnAwake\", \"EveryFrame\" or \"ViaScripting\"");
}

#[test]
fn the_modes_round_trip_through_the_file_and_a_baked_probe_writes_neither() {
    let mut set = two();
    set.edit(1, |p| p.refresh_mode = RefreshMode::OnAwake);
    set.add(Vec3::Y, Vec3::ONE);
    let text = serde_json::to_string(&set).unwrap();
    let back: ReflectionProbeSet = serde_json::from_str(&text).unwrap();
    let modes = |s: &ReflectionProbeSet| -> Vec<_> {
        s.probes.iter().map(|p| (p.mode, p.refresh_mode)).collect()
    };
    assert_eq!(modes(&back), modes(&set));
    let baked = serde_json::to_string(&set.probes[2]).unwrap();
    assert!(
        !baked.contains("mode"),
        "defaults stay out of the file: {baked}"
    );
}

#[test]
fn a_realtime_probe_is_manual_for_good() {
    let mut set = two();
    set.edit(0, |p| p.manual = false);
    assert!(set.probes[0].manual, "placement never moves it");
}

#[test]
fn a_render_finishes_once_its_probe_rendered_and_only_a_realtime_probe_takes_one() {
    let mut set = two();
    set.add(Vec3::Y, Vec3::ONE);
    assert_eq!(set.request_render(2), None, "a baked probe");
    assert_eq!(set.request_render(3), None, "past the set");
    let (a, b) = (
        set.request_render(0).unwrap(),
        set.request_render(1).unwrap(),
    );
    let again = set.request_render(0).unwrap();
    assert_eq!(set.renders.waiting(), [0, 1]);
    assert!(!set.renders.is_finished(a) && !set.renders.is_finished(0));
    set.renders.finish(0);
    assert!(set.renders.is_finished(a) && set.renders.is_finished(again));
    assert!(!set.renders.is_finished(b));
    assert!(!set.renders.is_finished(again + 1), "never issued");
}

#[test]
fn removing_a_probe_drops_its_renders_and_moves_the_later_ones_down() {
    let mut set = two();
    let first = set.request_render(0).unwrap();
    let second = set.request_render(1).unwrap();
    set.remove(0);
    assert!(set.renders.is_finished(first), "its probe is gone");
    assert_eq!(set.renders.waiting(), [0], "probe 1 is probe 0 now");
    set.renders.finish(0);
    assert!(set.renders.is_finished(second));
    let third = set.request_render(0).unwrap();
    set.clear();
    assert!(set.renders.is_finished(third));
}

#[test]
fn slicing_and_fade_round_trip_clamp_and_stay_out_of_the_file_at_their_defaults() {
    let mut set = two();
    set.edit(0, |p| {
        (p.time_slicing, p.fade_time) = (TimeSlicing::IndividualFaces, 99.0);
    });
    set.edit(1, |p| p.fade_time = f32::NAN);
    assert_eq!(
        (set.probes[0].fade_time, set.probes[1].fade_time),
        (10.0, 0.5)
    );
    let text = serde_json::to_string(&set).unwrap();
    let back: ReflectionProbeSet = serde_json::from_str(&text).unwrap();
    let first = &back.probes[0];
    assert_eq!(first.time_slicing, TimeSlicing::IndividualFaces);
    assert_eq!(first.fade_time, 10.0);
    let second = serde_json::to_string(&back.probes[1]).unwrap();
    assert!(!second.contains("fade_time") && !second.contains("time_slicing"));
    set.edit(1, |p| p.fade_time = -1.0);
    assert_eq!(set.probes[1].fade_time, 0.0);
}

#[test]
fn a_finished_update_answers_only_the_renders_asked_before_it_started() {
    let set = two();
    let early = set.request_render(0).unwrap();
    let started = set.renders.issued();
    let late = set.request_render(0).unwrap();
    let other = set.request_render(1).unwrap();
    set.renders.finish_through(0, started);
    assert!(set.renders.is_finished(early));
    assert!(!set.renders.is_finished(late) && !set.renders.is_finished(other));
}
