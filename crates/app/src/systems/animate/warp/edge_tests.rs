//! Motion warping through the mover, on a graph node, and under time scale and speed.

use glam::Vec3;

use super::super::tests::add_box;
use super::rig::{at, graph, landed, Rig, Sample, END, START, TICKS};
use rusty_components::CharacterControllerComponent;

const CM: f32 = 0.01;
const TARGET: Vec3 = Vec3::new(1.4, 0.0, 0.3);

fn jab(rig: &mut Rig) -> Vec<Sample> {
    rig.tick();
    rig.play("Jab");
    rig.target("Strike", TARGET, None);
    rig.run(TICKS)
}

#[test]
fn a_character_controller_meeting_a_wall_stops_at_the_wall() {
    let mut rig = Rig::new(graph("Idle", true, false));
    let face = {
        let mut s = rig.scene.borrow_mut();
        let cc = CharacterControllerComponent::default();
        s.world.set_character_controller(rig.id, Some(cc));
        add_box(&mut s, Vec3::new(1.3, 0.0, 0.0), Vec3::new(0.2, 4.0, 4.0));
        1.2
    };
    rig.tick();
    rig.play("Jab");
    rig.target("Strike", Vec3::X * 2.5, None);
    let trace = rig.run(TICKS);
    let reached = trace.iter().map(|s| s.position.x).fold(f32::MIN, f32::max);
    assert!(reached < face, "never through the wall: {reached}");
    assert!(reached > 0.5, "it closed in: {reached}");
}

#[test]
fn a_window_on_a_graph_clip_node_warps_as_one_on_a_montage_does() {
    let mut rig = Rig::new(graph("Lunge", true, false));
    rig.target("Strike", TARGET + Vec3::X * 0.5, None);
    let trace = rig.run(TICKS);
    let landed = at(&trace, END).position;
    // The node starts at bind, a tick before the montage would: its own start is the origin.
    assert!(landed.distance(TARGET + Vec3::X * 0.5) < CM, "{landed}");
}

#[test]
fn half_time_scale_lands_on_the_same_point() {
    let mut rig = Rig::new(graph("Idle", true, false));
    rig.gw.time().borrow_mut().set_time_scale(0.5);
    rig.tick();
    rig.play("Jab");
    rig.target("Strike", TARGET, None);
    let trace = rig.run(TICKS * 2);
    let landed = at(&trace, END).position;
    assert!(landed.distance(TARGET) < CM, "{landed}");
}

#[test]
fn the_animators_speed_lands_on_the_same_point() {
    let mut rig = Rig::new(graph("Idle", true, false));
    rig.with_anim(|a| a.speed = 1.7);
    let landed = landed(&jab(&mut rig));
    assert!(landed.distance(TARGET) < CM, "{landed}");
}

#[test]
fn a_target_set_inside_the_window_warps_from_where_the_entity_is() {
    let mut rig = Rig::new(graph("Idle", true, false));
    rig.tick();
    rig.play("Jab");
    let mut trace = rig.run(30); // 0.5 s: half the window played as authored
    let mid = trace.last().expect("samples").position;
    assert!(mid.distance(Vec3::X) < 1e-3, "authored so far: {mid}");
    rig.target("Strike", TARGET, None);
    trace.extend(rig.run(TICKS - 30));
    let landed = at(&trace, END).position;
    assert!(landed.distance(TARGET) < CM, "{landed}");
}

#[test]
fn a_target_replaced_mid_window_is_the_one_reached() {
    let mut rig = Rig::new(graph("Idle", true, false));
    rig.tick();
    rig.play("Jab");
    rig.target("Strike", Vec3::new(2.0, 0.0, -1.0), None);
    let mut trace = rig.run(25);
    rig.target("Strike", TARGET, None);
    trace.extend(rig.run(TICKS - 25));
    let landed = at(&trace, END).position;
    assert!(landed.distance(TARGET) < CM, "{landed}");
}

#[test]
fn a_target_cleared_mid_window_leaves_the_rest_authored() {
    let mut rig = Rig::new(graph("Idle", true, false));
    rig.tick();
    rig.play("Jab");
    rig.target("Strike", TARGET, None);
    let mut trace = rig.run(25);
    let cleared = trace.last().expect("samples").position;
    rig.with_anim(|a| a.warp_targets.clear("Strike"));
    trace.extend(rig.run(TICKS - 25));
    let landed = at(&trace, END).position;
    let authored = Vec3::X * (2.0 * (END - trace[24].time));
    assert!(
        (landed - cleared).distance(authored) < 1e-3,
        "{landed} from {cleared}"
    );
    assert!(START < trace[24].time, "cleared inside the window");
}

#[test]
fn a_window_past_the_clips_end_ends_with_the_clip() {
    let mut g = graph("Idle", true, false);
    g.montages[0].warps[0].end = 1.5;
    let mut rig = Rig::new(g);
    rig.tick();
    rig.play("Jab");
    rig.target("Strike", Vec3::new(2.5, 0.0, 0.5), None);
    let trace = rig.run(TICKS);
    let end = at(&trace, 1.0).position;
    assert!(end.distance(Vec3::new(2.5, 0.0, 0.5)) < CM, "{end}");
}
