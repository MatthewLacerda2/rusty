use glam::Vec3;

use crate::create::{create_entity, Primitive};
use crate::Scene;

fn crate_scene() -> (Scene, u32) {
    let mut scene = Scene::new();
    let id = create_entity(&mut scene, "Crate", Some(Primitive::Box));
    scene.take_edited();
    (scene, id)
}

#[test]
fn a_write_inside_the_window_is_an_edit_and_an_empty_window_is_none() {
    let (mut scene, id) = crate_scene();
    scene.begin_edits();
    scene.pause_edits();
    assert!(!scene.commit_edits(), "nothing written");
    assert!(!scene.take_edited());
    scene.begin_edits();
    scene.world.set_name(id, "Barrel".into());
    assert!(scene.commit_edits());
    assert!(scene.take_edited());
    assert!(!scene.take_edited(), "taken once");
}

#[test]
fn a_write_between_windows_is_no_edit_and_a_drag_lands_at_its_commit() {
    let (mut scene, id) = crate_scene();
    scene.begin_edits();
    scene.pause_edits();
    // The frame's followers, the watch, the render: outside the editor's work.
    scene.world.set_name(id, "Watched".into());
    for x in 1..4 {
        scene.begin_edits(); // each frame of a drag resumes the window
        scene.world.transform_mut(id).expect("live").position.x = x as f32;
        scene.pause_edits();
        assert!(!scene.take_edited(), "held open until the release");
    }
    assert!(scene.commit_edits());
    assert!(scene.take_edited());
}

#[test]
fn an_idle_frame_borrowing_the_transform_unmoved_is_no_edit() {
    let (mut scene, id) = crate_scene();
    scene.begin_edits();
    drop(scene.world.transform_mut(id));
    assert!(!scene.commit_edits());
}

#[test]
fn a_bake_under_unrecorded_mid_drag_is_no_edit_and_the_drag_still_is() {
    let (mut scene, id) = crate_scene();
    scene.begin_edits();
    scene.unrecorded(|s| {
        s.probes.add_probe(Vec3::Y);
        s.world.set_name(id, "Baked".into());
    });
    scene.pause_edits();
    assert!(!scene.commit_edits(), "the bake is no edit");
    scene.begin_edits();
    scene.ambient_intensity = 0.25;
    scene.unrecorded(|s| s.probes.add_probe(Vec3::Z));
    assert!(
        !scene.commit_edits(),
        "the bake split the drag; this half wrote nothing"
    );
    assert!(scene.take_edited(), "the setting written before the bake");
}

#[test]
fn a_changed_setting_is_an_edit_and_a_nan_probe_on_an_idle_frame_is_none() {
    let mut scene = Scene::new();
    scene.probes.add_probe(Vec3::NAN);
    scene.begin_edits();
    scene.pause_edits();
    assert!(!scene.commit_edits(), "NaN never equals itself");
    scene.begin_edits();
    scene.probes.set_manual(0, true);
    assert!(scene.commit_edits(), "the flag is an edit");
    scene.begin_edits();
    assert!(!scene.commit_edits(), "the new settings are the baseline");
}

#[test]
fn in_play_a_write_is_weighed_at_each_pause_and_nothing_commits() {
    let (mut scene, id) = crate_scene();
    scene.set_playing(true);
    scene.begin_edits();
    scene.world.set_name(id, "Played".into());
    scene.pause_edits();
    assert!(scene.take_edited(), "weighed before the sim runs");
    scene.begin_edits();
    scene.ambient_intensity = 0.25;
    assert!(!scene.commit_edits(), "Play weighs no setting");
    assert!(!scene.take_edited());
}

#[test]
fn forgetting_drops_an_open_window() {
    let (mut scene, id) = crate_scene();
    scene.begin_edits();
    scene.world.set_name(id, "Loaded".into());
    scene.forget_edits();
    assert!(!scene.commit_edits(), "a load is no edit");
}
