use super::super::tests::{camera, scene_with_group};
use super::super::LodSelection;
use super::*;
use rusty_scene::view_mode::ViewMode;
use rusty_scene::Camera;

/// The group and two copies of it, their renderers 10 and 20 above its own.
fn three() -> Scene {
    let (mut scene, group) = scene_with_group(4.0);
    let lod = scene.world.lod_group(group).unwrap().clone();
    for i in 1..3u32 {
        let id = scene.world.spawn(format!("Copy_{i}"));
        scene.world.transform_mut(id).unwrap().position.z = -8.0 * i as f32;
        let mut lod = lod.clone();
        let renderers = lod.levels.iter_mut().flat_map(|l| &mut l.renderers);
        renderers.for_each(|r| *r += i * 10);
        lod.fade_mode = rusty_components::LodFadeMode::CrossFade;
        scene.world.set_lod_group(id, Some(lod));
    }
    scene
}

fn walk(groups: &mut Groups) {
    let mut stamps = Vec::new();
    for step in 0..80 {
        let mut cam: Camera = camera();
        cam.position.z = (step / 2) as f32 * 2.5 - 30.0;
        let fresh = LodSelection::for_view(groups, &cam, ViewMode::SHADED, true);
        let kept = LodSelection::for_shadows(groups, &cam);
        assert_eq!(kept.pick, fresh.pick, "at step {step}");
        stamps.push((kept.stamp, fresh.pick));
    }
    for pair in stamps.windows(2) {
        assert_eq!(pair[0].0 == pair[1].0, pair[0].1 == pair[1].1);
    }
}

#[test]
fn a_pick_made_from_the_last_one_is_the_pick_made_afresh() {
    walk(&mut Groups::of(&three()));
}

#[test]
fn groups_that_share_a_renderer_pick_as_afresh_too() {
    let mut scene = three();
    let ids = scene.world.ids_with_lod_group();
    let mut lod = scene.world.lod_group_mut(ids[1]).unwrap();
    lod.levels[1].renderers.push(101);
    drop(lod);
    let mut groups = Groups::of(&scene);
    assert!(groups.shared);
    walk(&mut groups);
}

#[test]
fn a_group_that_moves_under_a_still_eye_is_picked_again() {
    let mut scene = three();
    let mut groups = Groups::of(&scene);
    let near = LodSelection::for_shadows(&mut groups, &camera());
    let id = scene.world.ids_with_lod_group()[0];
    scene.world.transform_mut(id).unwrap().position.z = -90.0;
    groups.follow(&scene, LodDirty::Ids([id].into()));
    let far = LodSelection::for_shadows(&mut groups, &camera());
    assert!(near.stamp != far.stamp && !near.hides(102) && far.hides(102));
    assert!(groups.lists_as(&Groups::of(&scene)));
}
