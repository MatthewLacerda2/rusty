use glam::Vec3;

use super::*;
use rusty_components::{LodGroupComponent, LodLevel};
use rusty_scene::view_mode::ViewMode;

pub(super) fn scene_with_group(distance: f32) -> (Scene, u32) {
    let mut scene = Scene::new();
    let group = scene.world.spawn("Crate".to_string());
    scene.world.transform_mut(group).unwrap().position = Vec3::new(0.0, 0.0, -distance);
    let levels = [0.5, 0.1, 0.02]
        .into_iter()
        .zip(101..)
        .map(|(screen_height, r)| LodLevel {
            screen_height,
            renderers: vec![r],
            ..Default::default()
        })
        .collect();
    let lod = LodGroupComponent {
        levels,
        size: 2.0,
        ..Default::default()
    };
    scene.world.set_lod_group(group, Some(lod));
    (scene, group)
}

pub(super) fn camera() -> Camera {
    let mut cam = Camera::new(Vec3::ZERO, -90.0, 0.0);
    cam.fov = 90.0;
    cam
}

fn height_in(cam: &Camera, scene: &Scene, group: u32) -> f32 {
    let world = scene.world.local_to_world(group);
    screen_height(2.0, cam.position, Lens::of(cam), world)
}

fn hidden(sel: &LodSelection) -> Vec<u32> {
    let mut ids: Vec<u32> = (101..104).filter(|&id| sel.hides(id)).collect();
    ids.sort_unstable();
    ids
}

#[test]
fn screen_height_is_size_over_the_visible_height() {
    let (scene, group) = scene_with_group(4.0);
    let h = height_in(&camera(), &scene, group);
    assert!((h - 0.25).abs() < 1e-5, "2 m at 4 m under a 90° fov: {h}");
}

#[test]
fn each_distance_shows_exactly_one_level() {
    let cases = [
        (1.0, vec![102, 103]),
        (5.0, vec![101, 103]),
        (25.0, vec![101, 102]),
        (100.0, vec![101, 102, 103]),
    ];
    for (distance, expect) in cases {
        let (scene, _) = scene_with_group(distance);
        let sel = LodSelection::for_camera(&scene, &camera());
        assert_eq!(hidden(&sel), expect, "at {distance} m");
    }
}

#[test]
fn scaling_the_group_keeps_the_finer_level_farther() {
    let (mut scene, group) = scene_with_group(5.0);
    scene.world.transform_mut(group).unwrap().scale = Vec3::splat(3.0);
    let sel = LodSelection::for_camera(&scene, &camera());
    assert_eq!(hidden(&sel), vec![102, 103], "3x the size is LOD0 again");
}

#[test]
fn a_renderer_shared_with_the_shown_level_stays_visible() {
    let (mut scene, group) = scene_with_group(5.0);
    scene.world.lod_group_mut(group).unwrap().levels[2]
        .renderers
        .push(102);
    let sel = LodSelection::for_camera(&scene, &camera());
    assert!(!sel.hides(102), "LOD1 is shown and lists 102");
}

#[test]
fn the_static_bake_and_inactive_groups() {
    let (mut scene, group) = scene_with_group(100.0);
    assert_eq!(
        hidden(&LodSelection::finest(&Groups::of(&scene))),
        vec![102, 103]
    );
    scene.world.set_active(group, false);
    let sel = LodSelection::for_camera(&scene, &camera());
    assert!(hidden(&sel).is_empty(), "an inactive group hides nothing");
}

#[test]
fn an_orthographic_view_uses_the_held_half_height() {
    use rusty_components::{CameraComponent, Projection};
    use rusty_scene::rules::lens::MIN_ORTHO_SIZE;
    let (scene, group) = scene_with_group(4.0);
    let ortho = |size| CameraComponent {
        projection: Projection::Orthographic { size },
        ..CameraComponent::default()
    };
    let mut cam = camera();
    rusty_scene::camera::apply_lens(&mut cam, &ortho(5.0));
    let h = height_in(&cam, &scene, group);
    assert!((h - 0.2).abs() < 1e-6, "2 m under a 5 m half-height: {h}");
    rusty_scene::camera::apply_lens(&mut cam, &ortho(0.0));
    let h = height_in(&cam, &scene, group);
    assert_eq!(h, 2.0 / (2.0 * MIN_ORTHO_SIZE));
}

#[test]
fn levels_are_kept_only_under_lod_level() {
    let (scene, _) = scene_with_group(5.0);
    let shaded = LodSelection::for_view(&Groups::of(&scene), &camera(), ViewMode::SHADED, true);
    assert_eq!(shaded.level(102), None, "Shaded keeps no levels");
    let tracked = LodSelection::for_view(&Groups::of(&scene), &camera(), ViewMode::LOD_LEVEL, true);
    assert_eq!(tracked.level(101), None, "LOD0 is not shown at 5 m");
    assert_eq!(tracked.level(102), Some(1), "LOD1 is shown at 5 m");
    assert_eq!(tracked.level(999), None, "a mesh in no group");
    assert_eq!(hidden(&tracked), hidden(&shaded), "same hiding either way");
}

#[test]
fn a_renderer_listed_in_two_levels_takes_the_shown_one() {
    let (mut scene, group) = scene_with_group(5.0);
    scene.world.lod_group_mut(group).unwrap().levels[2]
        .renderers
        .push(102);
    let sel = LodSelection::for_view(&Groups::of(&scene), &camera(), ViewMode::LOD_LEVEL, true);
    assert_eq!(sel.level(102), Some(1), "shown in LOD1, so LOD1");
    assert!(!sel.hides(102));
}

#[test]
fn packed_proxy_keeps_the_volume_and_the_level_apart() {
    assert_eq!(packed_proxy(0, None), 0, "no volume, no level");
    assert_eq!(
        packed_proxy(7, None),
        7,
        "outside LodLevel the volume is as it was"
    );
    assert_eq!(
        packed_proxy(0, Some(0)),
        1 << LEVEL_SHIFT,
        "LOD0 is 1 in the top bits"
    );
    assert_eq!(packed_proxy(5, Some(2)), (3 << LEVEL_SHIFT) | 5);
    assert_eq!(
        packed_proxy(5, Some(40)),
        (15 << LEVEL_SHIFT) | 5,
        "held at 15"
    );
    let packed = packed_proxy(5, Some(3));
    assert_eq!(
        packed & ((1 << LEVEL_SHIFT) - 1),
        5,
        "the volume reads back"
    );
}
