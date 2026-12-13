//! A character with longer legs strides farther, and warps to the same point.

use std::cell::RefCell;
use std::rc::Rc;

use glam::Vec3;

use crate::animation::test_lengths::{character, LEGS};
use crate::game::game_tests::{world_with, DT};
use rusty_asset::animation_graph::{self, AnimationGraph};
use rusty_asset::humanoid::rig_fixture::{rig, walk, Shape};
use rusty_components::{ActiveMontage, WarpTarget};
use rusty_scene::Scene;

/// The walk as a montage with the window `Stride` over 0.25–0.75 s; where the entity stands at
/// the window's start and at its end, a target `offset` from the start set or not.
fn stride(factor: f32, offset: Option<Vec3>) -> (Vec3, Vec3) {
    let skin = rig(Shape::default());
    let clip = walk(&skin);
    let graph: AnimationGraph = serde_json::from_value(serde_json::json!({
        "nodes": [{ "name": "Walk", "clip": "Walk", "is_loop": true }],
        "edges": [], "entry": "Walk",
        "montages": [{ "name": "Stride", "clip": "Walk", "blend_in": 0, "blend_out": 0,
            "warps": [{ "name": "Stride", "start": 0.25, "end": 0.75 }] }]
    }))
    .expect("a graph");
    let path = rusty_test_support::temp::dir().join(format!("stride{factor}.animgraph"));
    animation_graph::save(&path, &graph).expect("saved");
    let mut scene = Scene::new();
    let id = character(&mut scene, &skin, &clip, &LEGS.map(|b| (b, factor)));
    let montage = ActiveMontage::resolve(Some(&graph), &[clip], "Stride", (None, None, 1.0));
    if let Some(mut a) = scene.world.animator_mut(id) {
        a.graph = Some(path.to_string_lossy().into_owned());
        a.apply_root_motion = true;
        a.bake_rotation_into_pose = true; // the walk's hip sway, kept out of the heading
        a.montages.play(montage.expect("a montage"));
    }
    let scene = Rc::new(RefCell::new(scene));
    let mut gw = world_with(Rc::clone(&scene));
    gw.set_playing(true);
    let mut tick_until = |t: f32| loop {
        gw.tick(DT);
        let s = scene.borrow();
        let time = s.world.animator(id).expect("an animator").montages.playing[0].time;
        if time >= t - 1e-4 {
            return s.world.world_position(id);
        }
    };
    let start = tick_until(0.25);
    if let Some(offset) = offset {
        let target = WarpTarget {
            name: "Stride".to_string(),
            position: start + offset,
            yaw: None,
        };
        let mut s = scene.borrow_mut();
        s.world
            .animator_mut(id)
            .expect("an animator")
            .warp_targets
            .set(target);
    }
    (start, tick_until(0.75))
}

#[test]
fn a_leg_factor_of_one_point_two_strides_farther_and_warps_to_the_same_point() {
    let travel = |f| {
        let (start, end) = stride(f, None);
        end - start
    };
    let (own, long) = (travel(1.0), travel(1.2));
    assert!(
        long.length() > own.length() + 0.03,
        "longer legs: {long} vs {own}"
    );
    let offset = Vec3::new(0.3, 0.0, 0.8);
    for factor in [1.0, 1.2] {
        let (start, end) = stride(factor, Some(offset));
        let off = end - (start + offset);
        assert!(off.length() < 0.01, "factor {factor}: off by {off}");
    }
}
