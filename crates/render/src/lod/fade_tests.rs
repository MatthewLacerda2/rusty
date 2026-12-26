use glam::Vec3;

use super::tests::{camera, scene_with_group};
use super::*;
use rusty_components::LodFadeMode;

/// LOD0 to LOD2 end at 0.5, 0.1 and 0.02 of the screen; a 2 m group at `distance` covers
/// `1 / distance` of it.
fn fading(distance: f32) -> Scene {
    let (mut scene, group) = scene_with_group(distance);
    let mut lod = scene.world.lod_group_mut(group).unwrap();
    lod.fade_mode = LodFadeMode::CrossFade;
    lod.levels.iter_mut().for_each(|l| l.fade_width = 0.5);
    drop(lod);
    scene
}

fn fades(scene: &Scene) -> [u8; 3] {
    let sel = LodSelection::for_camera(scene, &camera());
    [101, 102, 103].map(|id| sel.fade(id))
}

#[test]
fn both_levels_of_a_fade_are_drawn_and_share_the_pixels() {
    // Half way down LOD0's band, 0.75 to 0.5.
    let scene = fading(1.0 / 0.625);
    let sel = LodSelection::for_camera(&scene, &camera());
    assert_eq!(
        [101, 102, 103].map(|id| sel.hides(id)),
        [false, false, true]
    );
    assert_eq!(fades(&scene), [64, 64 | FADE_IN, 0]);
    let ids: Vec<u32> = sel.fading().collect();
    assert_eq!(ids, [101, 102]);
}

#[test]
fn the_last_level_fades_to_nothing() {
    let scene = fading(1.0 / 0.04);
    assert_eq!(fades(&scene), [0, 0, 64]);
}

#[test]
fn a_fade_that_rounds_to_one_level_draws_that_level_alone() {
    for (height, shown) in [(0.7499, 101), (0.5001, 102)] {
        let scene = fading(1.0 / height);
        assert_eq!(fades(&scene), [0; 3], "at {height}");
        let sel = LodSelection::for_camera(&scene, &camera());
        let drawn: Vec<u32> = (101..104).filter(|&id| !sel.hides(id)).collect();
        assert_eq!(drawn, [shown], "at {height}");
    }
}

#[test]
fn a_renderer_both_levels_list_is_drawn_whole() {
    let mut scene = fading(1.0 / 0.625);
    let group = scene.world.ids_with_lod_group()[0];
    let mut lod = scene.world.lod_group_mut(group).unwrap();
    lod.levels[0].renderers.push(104);
    lod.levels[1].renderers.push(104);
    drop(lod);
    let sel = LodSelection::for_camera(&scene, &camera());
    assert_eq!((sel.fade(104), sel.hides(104)), (0, false));
    assert_eq!(sel.fade(101), 64);
}

#[test]
fn a_capture_and_the_static_bake_never_fade() {
    let scene = fading(1.0 / 0.625);
    let capture = LodSelection::for_view(&Groups::of(&scene), &camera(), ViewMode::SHADED, false);
    for sel in [capture, LodSelection::finest(&Groups::of(&scene))] {
        assert_eq!((sel.fading().count(), sel.dithers()), (0, false));
        assert_eq!([101, 102].map(|id| sel.hides(id)), [false, true]);
    }
}

#[test]
fn lod_level_keeps_both_levels_of_a_fade() {
    let scene = fading(1.0 / 0.625);
    let sel = LodSelection::for_view(&Groups::of(&scene), &camera(), ViewMode::LOD_LEVEL, true);
    assert_eq!([101, 102].map(|id| sel.level(id)), [Some(0), Some(1)]);
}

#[test]
fn a_fade_leaves_the_motion_history_index_alone() {
    let packed = packed_motion(77, 64 | FADE_IN);
    assert_eq!(packed & ((1 << FADE_SHIFT) - 1), 77);
    assert_eq!(packed >> FADE_SHIFT, u32::from(64 | FADE_IN));
    assert_eq!(packed_motion(77, 0), 77);
}

#[test]
fn a_group_the_camera_stands_in_shows_its_finest_level_whole() {
    let mut scene = fading(1.0);
    let group = scene.world.ids_with_lod_group()[0];
    scene.world.transform_mut(group).unwrap().position = Vec3::ZERO;
    let sel = LodSelection::for_camera(&scene, &camera());
    assert_eq!((sel.fade(101), sel.hides(101)), (0, false));
}
