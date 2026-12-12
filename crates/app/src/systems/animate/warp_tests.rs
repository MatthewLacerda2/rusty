//! Motion warping lands the window's end on the target, and changes nothing without one.

use glam::Vec3;

use super::warp_rig::{at, bits, graph, Rig, END, START, TICKS};

const CM: f32 = 0.01;

fn jab(target: Option<(&str, Vec3, Option<f32>)>) -> Vec<super::warp_rig::Sample> {
    let mut rig = Rig::new(graph("Idle", true, false));
    rig.tick();
    rig.play("Jab");
    if let Some((name, position, yaw)) = target {
        rig.target(name, position, yaw);
    }
    rig.run(TICKS)
}

#[test]
fn a_target_ahead_short_long_or_aside_is_reached_at_the_windows_end() {
    for offset in [Vec3::X * 0.6, Vec3::X * 1.5, Vec3::new(1.0, 0.0, 0.4)] {
        let start = Vec3::X * 0.5; // the clip's authored travel before the window
        let target = start + offset;
        let trace = jab(Some(("Strike", target, None)));
        let before = at(&trace, START).position;
        assert!(before.distance(start) < 1e-3, "authored before: {before}");
        let landed = at(&trace, END).position;
        assert!(landed.distance(target) < CM, "{landed} vs {target}");
        let last = trace.last().expect("samples").position;
        let after = last - landed;
        assert!(
            after.distance(Vec3::X * 0.5) < 1e-3,
            "authored after: {after}"
        );
    }
}

#[test]
fn a_yaw_target_is_faced_at_the_windows_end() {
    let trace = jab(Some(("Strike", Vec3::X * 1.5, Some(40.0))));
    let end = at(&trace, END);
    assert!((end.yaw - 40.0).abs() < 0.5, "faces 40°: {}", end.yaw);
    assert!(
        end.position.distance(Vec3::X * 1.5) < CM,
        "{}",
        end.position
    );
    assert!(
        at(&trace, START).yaw.abs() < 1e-4,
        "no turn before the window"
    );
}

#[test]
fn without_a_target_the_path_is_bit_identical_to_a_clip_without_windows() {
    let plain = {
        let mut rig = Rig::new(graph("Idle", false, false));
        rig.tick();
        rig.play("Jab");
        rig.run(TICKS)
    };
    let untargeted = jab(None);
    let elsewhere = jab(Some(("Other", Vec3::new(5.0, 0.0, 5.0), Some(90.0))));
    assert_eq!(bits(&untargeted), bits(&plain));
    assert_eq!(bits(&elsewhere), bits(&plain), "a target no window names");
    let end = plain.last().expect("samples").position;
    assert!(end.distance(Vec3::X * 2.0) < 1e-3, "authored: {end}");
}

#[test]
fn an_in_place_clip_spreads_the_offset_over_the_window() {
    let mut rig = Rig::new(graph("Idle", true, false));
    rig.tick();
    rig.play("Hit");
    let target = Vec3::new(1.0, 0.0, -0.3);
    rig.target("Strike", target, None);
    let trace = rig.run(TICKS);
    assert!(at(&trace, START).position.length() < 1e-4, "still before");
    let mid = at(&trace, 0.5).position;
    assert!(
        mid.distance(target * 0.5) < 0.03,
        "half-way at mid-window: {mid}"
    );
    let landed = at(&trace, END).position;
    assert!(landed.distance(target) < CM, "{landed}");
    let last = trace.last().expect("samples").position;
    assert!(last.distance(landed) < 1e-4, "still after: {last}");
}

#[test]
fn two_runs_take_the_same_path() {
    let run = || jab(Some(("Strike", Vec3::new(1.3, 0.0, 0.2), Some(15.0))));
    assert_eq!(bits(&run()), bits(&run()));
}
