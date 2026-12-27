//! A piece moved by hand on a whole-model instance, through a Scale Factor change.

use glam::Vec3;

use super::{committed, named};
use crate::asset_instance::{instantiate_asset, set_model_scale_factor};
use crate::break_instance::follow_scale;
use crate::serialize::{apply_scene_data, to_scene_data};
use rusty_scene::Scene;

#[test]
fn a_piece_moved_by_hand_on_a_whole_model_keeps_its_place_at_another_factor() {
    let path = committed("vase.glb", "rusty_3209_moved.glb");
    let mut scene = Scene::new();
    instantiate_asset(&mut scene, &path, None, Vec3::Y).unwrap();
    let [moved, slid, unmoved] =
        ["Vase_BREAK0", "Vase_BREAK1", "Vase_BREAK2"].map(|n| named(&scene, n));
    let at = |scene: &Scene, id: u32| scene.world.transform(id).unwrap().position;
    scene.world.transform_mut(moved).unwrap().position = Vec3::splat(2.0);
    scene.world.transform_mut(slid).unwrap().position.x = 2.0;
    let (slid_at, unmoved_at) = (at(&scene, slid), at(&scene, unmoved));
    assert!(slid_at.y.abs().max(slid_at.z.abs()) > 0.01 && unmoved_at.length() > 0.01);
    let expected = [
        (moved, Vec3::splat(2.0)),
        (slid, (slid_at * 0.01).with_x(2.0)),
        (unmoved, unmoved_at * 0.01),
    ];
    let saved = to_scene_data(&scene);
    let edits = |scene: &Scene| {
        let entities = to_scene_data(scene).entities.into_iter();
        let links = entities.filter_map(|e| Some((e.id, e.prefab_link?.overrides.modifications)));
        links.collect::<Vec<_>>()
    };
    let before = edits(&scene);
    let paths = |id: u32| before.iter().find(|(i, _)| *i == id).unwrap().1.len();
    assert_eq!([moved, slid, unmoved].map(paths), [3, 1, 0], "{before:?}");

    // The scene is closed while the factor changes.
    set_model_scale_factor(&mut Scene::new(), &path, 0.01).unwrap();

    let mut read = saved.entities.clone();
    follow_scale(&mut read);
    let mut loaded = Scene::new();
    apply_scene_data(&mut loaded, saved);
    for (id, place) in expected {
        let entity = read.iter().find(|e| e.id == id).unwrap();
        for now in [entity.transform.position, at(&loaded, id)] {
            assert!(
                now.abs_diff_eq(place, 1e-6),
                "{}: {now} {place}",
                entity.name
            );
        }
    }
    assert_eq!(edits(&loaded), before);
}
