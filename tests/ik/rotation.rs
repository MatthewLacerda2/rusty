//! The two-bone tip's rotation goal (`SetIKRotation*`): reached by weight, independent of the
//! position goal, undone, refused on aim chains, saved, mirrored, deterministic.

use glam::Quat;

use super::{play, rig_with, REACH};

pub const GOAL: &str = "Animator.SetIKRotation(id, 'Arm', 0, 90, 0)\n";
pub const ARM: &str = "Animator.AddTwoBoneIK(id, 'Arm', 'spine', 'arm', 'finger')\n";

pub fn script(body: &str) -> String {
    format!("return {{ Start = function(id)\n{ARM}{body}end }}")
}

pub fn goal() -> Quat {
    Quat::from_euler(glam::EulerRot::YXZ, 90f32.to_radians(), 0.0, 0.0)
}

pub fn rot(gw: &rusty::app::GameWorld, rig: u32, bone: &str) -> Quat {
    let s = gw.scene().borrow();
    let tip = s.find_bone(rig, bone).unwrap();
    s.world.world_rotation(tip)
}

pub fn local(gw: &rusty::app::GameWorld, rig: u32, bone: &str) -> Quat {
    let s = gw.scene().borrow();
    let q = s
        .world
        .transform(s.find_bone(rig, bone).unwrap())
        .unwrap()
        .rotation;
    q
}

pub fn run(body: &str, ticks: usize) -> (rusty::app::GameWorld, u32) {
    let (scene, rig) = rig_with(&script(body), |_, _| {});
    (play(scene, ticks), rig)
}

#[test]
fn the_tip_turns_to_the_goal_by_its_weight() {
    let (base, rig) = run("", 3);
    let start = rot(&base, rig, "finger");
    let full = start.angle_between(goal());
    for (w, share) in [(1.0, 1.0), (0.5, 0.5), (0.0, 0.0)] {
        let (gw, rig) = run(
            &format!("{GOAL}Animator.SetIKRotationWeight(id, 'Arm', {w})\n"),
            3,
        );
        let left = rot(&gw, rig, "finger").angle_between(goal());
        assert!(
            (left - full * (1.0 - share)).abs() < 1e-3,
            "w {w}: {left} of {full}"
        );
    }
    let (gw, rig) = run(
        &format!("{GOAL}Animator.SetIKRotationWeight(id, 'Arm', 0)\n"),
        3,
    );
    assert_eq!(
        local(&gw, rig, "finger"),
        local(&base, rig, "finger"),
        "weight 0 is a no-op"
    );
}

#[test]
fn rotation_alone_turns_only_the_tip() {
    let body = format!(
        "{GOAL}Animator.SetIKRotationWeight(id, 'Arm', 1)\nAnimator.SetIKWeight(id, 'Arm', 0)\n\
        Animator.SetIKTarget(id, 'Arm', 0.3, 1.7, 0.3)\n"
    );
    let (gw, rig) = run(&body, 3);
    let (base, _) = run("", 3);
    for bone in ["spine", "arm"] {
        assert_eq!(
            local(&gw, rig, bone),
            local(&base, rig, bone),
            "{bone} untouched"
        );
    }
    assert!(rot(&gw, rig, "finger").angle_between(goal()) < 1e-3);
    // And with no position target at all.
    let (gw, rig) = run(
        &format!("{GOAL}Animator.SetIKRotationWeight(id, 'Arm', 1)\n"),
        3,
    );
    assert!(rot(&gw, rig, "finger").angle_between(goal()) < 1e-3);
}

#[test]
fn a_goal_follows_the_position_solve_and_goes_back_when_removed_or_zeroed() {
    let (scene, rig) = rig_with(
        &REACH.replace(
            "Animator.SetIKHint",
            &format!("{GOAL}Animator.SetIKRotationWeight(id, 'Arm', 1)\nAnimator.SetIKHint"),
        ),
        |_, _| {},
    );
    let mut gw = play(scene, 3);
    assert!(
        rot(&gw, rig, "finger").angle_between(goal()) < 1e-3,
        "after the arm moved"
    );
    let (base, _) = run("", 3);
    gw.scene()
        .borrow_mut()
        .world
        .animator_mut(rig)
        .unwrap()
        .ik_mut("Arm")
        .unwrap()
        .rotation_weight = 0.0;
    gw.scene()
        .borrow_mut()
        .world
        .animator_mut(rig)
        .unwrap()
        .ik_mut("Arm")
        .unwrap()
        .target = None;
    crate::play::run(&mut gw, 30);
    for bone in ["spine", "arm", "finger"] {
        assert_eq!(
            local(&gw, rig, bone),
            local(&base, rig, bone),
            "{bone} restored, no drift"
        );
    }
}
