//! Motion warping's lifecycle: what stops a window warping, and what a target outlives.

use glam::Vec3;

use super::warp_rig::{at, graph, landed, Rig, Sample, END, TICKS};

const CM: f32 = 0.01;
const TARGET: Vec3 = Vec3::new(1.4, 0.0, 0.3);

/// Per-tick moves from tick `from` on.
fn moves(trace: &[Sample], from: usize) -> Vec<Vec3> {
    trace[from..]
        .windows(2)
        .map(|w| w[1].position - w[0].position)
        .collect()
}

fn assert_same_moves(a: &[Vec3], b: &[Vec3]) {
    assert_eq!(a.len(), b.len());
    for (x, y) in a.iter().zip(b) {
        assert!(x.distance(*y) < 1e-5, "{x} vs {y}");
    }
}

/// The `Jab` montage, its target set or not, with `then` run at tick 30 (mid-window).
fn jab(targeted: bool, then: impl Fn(&mut Rig)) -> Vec<Sample> {
    let mut rig = Rig::new(graph("Idle", true, false));
    rig.tick();
    rig.play("Jab");
    if targeted {
        rig.target("Strike", TARGET, None);
    }
    let mut trace = rig.run(30);
    then(&mut rig);
    trace.extend(rig.run(TICKS - 30));
    trace
}

#[test]
fn a_montage_interrupted_mid_window_stops_warping() {
    let stop = |rig: &mut Rig| {
        rig.with_anim(|a| a.montages.stop(None, Some(0.1)));
    };
    let (warped, plain) = (jab(true, stop), jab(false, stop));
    assert_same_moves(&moves(&warped, 30), &moves(&plain, 30));
    let before = warped[29].position;
    assert!(
        before.distance(plain[29].position) > 0.05,
        "it warped before"
    );
}

#[test]
fn a_montage_the_slot_hands_to_another_mid_window_hands_over_the_target() {
    let mut rig = Rig::new(graph("Idle", true, false));
    rig.tick();
    rig.play("Jab");
    rig.target("Strike", TARGET, None);
    rig.run(30);
    rig.play("Hit");
    // `Hit` carries a window of the same name: it warps from where `Jab` left off.
    let trace = rig.run(TICKS);
    let landed = at(&trace, END).position;
    assert!(landed.distance(TARGET) < CM, "{landed}");
}

#[test]
fn a_looping_node_warps_on_each_pass() {
    let mut rig = Rig::new(graph("Lunge", true, true));
    rig.target("Strike", TARGET, None);
    let first = rig.run(TICKS);
    let second = rig.run(60);
    assert!(landed(&first).distance(TARGET) < CM, "{}", landed(&first));
    let again = landed(&second);
    assert!(
        again.distance(TARGET) < CM,
        "pulled back on the second pass: {again}"
    );
}

#[test]
fn a_node_left_by_a_crossfade_or_a_hard_cut_stops_warping() {
    for cut in [true, false] {
        let run = |targeted: bool| {
            let mut rig = Rig::new(graph("Lunge", true, false));
            if targeted {
                rig.target("Strike", TARGET, None);
            }
            let mut trace = rig.run(30);
            rig.with_anim(|a| match cut {
                true => a.play("Strike".to_string()), // what `Ragdoll.GetUp` does with its clip
                false => a.crossfade("Idle".to_string(), 0.2),
            });
            trace.extend(rig.run(30));
            trace
        };
        let (warped, plain) = (run(true), run(false));
        assert_same_moves(&moves(&warped, 30), &moves(&plain, 30));
    }
}

#[test]
fn with_root_motion_off_a_target_warns_once_and_nothing_moves() {
    let mut rig = Rig::new(graph("Idle", true, false));
    rig.with_anim(|a| a.apply_root_motion = false);
    rig.tick();
    rig.play("Jab");
    rig.target("Strike", TARGET, None);
    let trace = rig.run(TICKS);
    assert!(trace.iter().all(|s| s.position == Vec3::ZERO));
    let console = rig.gw.console().borrow();
    let warned = console.messages.iter();
    let warned = warned.filter(|(m, _)| m.contains("warp window 'Strike'"));
    assert_eq!(warned.count(), 1, "warned once");
}

#[test]
fn targets_are_runtime_state_that_stop_and_a_save_drop() {
    let mut rig = Rig::new(graph("Idle", true, false));
    rig.tick();
    rig.target("Strike", TARGET, None);
    let saved = serde_json::to_value(&*rig.scene.borrow().world.animator(rig.id).unwrap());
    assert!(!saved.unwrap().to_string().contains("Strike"), "not saved");
    rig.gw.set_playing(false);
    rig.tick();
    assert!(
        rig.with_anim(|a| a.warp_targets.is_empty()),
        "Stop restores"
    );
}
