//! A warp stacks as the root motion it was measured against does: an override covering the root
//! takes the warp below with it, and a root-covering extra layer's node warps too.

use glam::Vec3;

use super::rig::{graph, landed, Rig, TICKS};
use crate::animation::root_motion::{stack_warps, Warp};
use rusty_asset::animation_graph::{AnimationGraph, LayerBlending};
use rusty_components::{RootMotion, WarpTarget};

const CM: f32 = 0.01;
const TARGET: Vec3 = Vec3::new(1.4, 0.0, 0.3);

#[test]
fn a_full_body_montage_without_windows_ends_the_node_warp_below_it() {
    let lunge = |targeted: bool| {
        let mut rig = Rig::new(graph("Lunge", true, false));
        if targeted {
            rig.target("Strike", TARGET, None);
        }
        let mut trace = rig.run(30); // mid-window
        rig.play("Flinch");
        trace.extend(rig.run(TICKS - 30));
        trace
    };
    let (warped, plain) = (lunge(true), lunge(false));
    assert!(
        warped[29].position.distance(plain[29].position) > 0.05,
        "it warped before the flinch"
    );
    // The in-place flinch owns the root: neither run moves once it plays.
    let still = warped[31].position;
    for s in &warped[31..] {
        assert!(s.position.distance(still) < 1e-5, "{} slid", s.position);
    }
}

fn warp(weight: f32) -> Warp {
    let target = WarpTarget {
        name: "Strike".to_string(),
        position: TARGET,
        yaw: None,
    };
    Warp {
        target,
        authored: RootMotion::ZERO,
        remaining: RootMotion::ZERO,
        share: 0.5,
        weight,
        travels: true,
        turns: true,
    }
}

fn weights(warps: &[Warp]) -> Vec<f32> {
    warps.iter().map(|w| w.weight).collect()
}

#[test]
fn an_override_scales_the_warps_below_and_an_additive_one_keeps_them() {
    let mut warps = vec![warp(1.0)];
    stack_warps(&mut warps, Some(warp(1.0)), LayerBlending::Override, 0.25);
    assert_eq!(weights(&warps), [0.75, 0.25]);
    stack_warps(&mut warps, None, LayerBlending::Additive, 0.5);
    assert_eq!(weights(&warps), [0.75, 0.25], "an additive one leaves them");
    stack_warps(&mut warps, Some(warp(0.5)), LayerBlending::Additive, 0.5);
    assert_eq!(weights(&warps), [0.75, 0.25, 0.25]);
    stack_warps(&mut warps, None, LayerBlending::Override, 1.0);
    assert!(warps.is_empty(), "a full override drops them");
}

fn layered(weight: f32) -> AnimationGraph {
    let w = serde_json::json!([{ "name": "Strike", "start": super::rig::START, "end": super::rig::END }]);
    serde_json::from_value(serde_json::json!({
        "nodes": [{ "name": "Idle", "clip": "Idle", "is_loop": true }],
        "edges": [],
        "entry": "Idle",
        "layers": [{
            "name": "Body", "weight": weight,
            "nodes": [{ "name": "Lunge", "clip": "Lunge", "warps": w }],
            "edges": [],
            "entry": "Lunge"
        }]
    }))
    .expect("a graph")
}

#[test]
fn a_root_covering_extra_layers_node_warps() {
    let mut rig = Rig::new(layered(1.0));
    rig.target("Strike", TARGET, None);
    let trace = rig.run(TICKS);
    let landed = landed(&trace);
    assert!(landed.distance(TARGET) < CM, "{landed}");
}
