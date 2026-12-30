use glam::Vec3;
use rusty_scene::Scene;
use rusty_test_support::logs;
use serde_json::json;

use super::fixture::{lay, place, said, worn, Project};

#[test]
fn a_call_reaches_every_child_and_leaves_what_no_file_made() {
    let project = Project::new("children");
    let mut scene = Scene::new();
    let street = scene.add_entity("Street".into());
    let (house, body) = place(&mut scene, &project.house("house"));
    let (porch, porch_body) = place(&mut scene, &project.house("porch"));
    scene.set_parent(house, Some(street)).unwrap();
    scene.set_parent(porch, Some(body)).unwrap();
    let cube = rusty_scene::create::create_drawn_entity(
        &mut scene,
        "Cube",
        Some(rusty_scene::create::Primitive::Box),
    );
    scene.set_parent(cube, Some(house)).unwrap();
    let was = worn(&scene, cube);
    let applied = project.apply(&mut scene, street, "old").unwrap();
    assert_eq!(applied.slots, 4);
    assert_eq!(worn(&scene, porch_body)[1], "old.metal.fine.0");
    assert_eq!(worn(&scene, cube), was);
}

#[test]
fn a_mesh_at_another_scale_is_measured_there_and_its_texels_are_warned_of() {
    let project = Project::new("scaled");
    let path = project.model("beam", &[(said("beam", "brick"), [0.5, 40.0])]);
    let mut scene = Scene::new();
    let (small, small_body) = place(&mut scene, &path);
    let (large, large_body) = place(&mut scene, &path);
    scene.world.transform_mut(large).unwrap().scale = Vec3::splat(4.0);
    let mut apply = |id| logs::during(|| drop(project.apply(&mut scene, id, "old").unwrap()));
    assert_eq!(apply(small), Vec::<String>::new());
    let notes = apply(large);
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(notes[0].contains("0.25 UV units"), "{notes:?}");
    assert_eq!(worn(&scene, small_body), ["old.brick.small.0"]);
    assert!(worn(&scene, large_body)[0].starts_with("old.brick.broad."));
}

#[test]
fn a_part_told_in_the_file_wins_over_the_measured_one() {
    let project = Project::new("told");
    let mut rail = said("rail", "metal");
    rail["extras"]["part_m"] = json!(0.03);
    let path = project.model("rail", &[(rail, [3.0, 1.1])]);
    let mut scene = Scene::new();
    let (root, body) = place(&mut scene, &path);
    project.apply(&mut scene, root, "old").unwrap();
    assert_eq!(worn(&scene, body), ["old.metal.fine.0"]);
}

#[test]
fn a_floor_whose_uvs_are_not_metres_is_warned_of_and_stops_nothing() {
    let project = Project::new("atlas");
    project.paving();
    let atlas = project.model("atlas", &[(said("walk", "walk"), [0.04, 0.4])]);
    let sound = project.model("sound", &[(said("walk", "walk"), [3.0, 20.0])]);
    let mut scene = Scene::new();
    let street = scene.add_entity("Street".into());
    let (atlas, atlas_body) = place(&mut scene, &atlas);
    let (sound, sound_body) = place(&mut scene, &sound);
    scene.world.transform_mut(atlas).unwrap().scale = Vec3::splat(50.0);
    for id in [atlas, sound] {
        lay(&mut scene, id);
        scene.set_parent(id, Some(street)).unwrap();
    }
    let notes = logs::during(|| drop(project.apply(&mut scene, street, "paving").unwrap()));
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(notes[0].contains("atlas.gltf") && notes[0].contains("0.02 UV units"));
    let key = &worn(&scene, atlas_body)[0];
    assert!(key.ends_with(".plain"), "{key}");
    let key = &worn(&scene, sound_body)[0];
    assert!(key.ends_with(".15000"), "{key}");
}

#[test]
fn a_floors_row_on_a_wall_is_warned_of() {
    let project = Project::new("upright");
    let row = json!({ "graph": "flat.graph.json", "faces": "floor" });
    let style = json!({ "wear": 0, "texels_per_m": 16, "surfaces": { "brick": row } });
    project.write("floor.style.json", &style.to_string());
    let path = project.model("wall", &[(said("wall", "brick"), [6.0, 5.0])]);
    let mut scene = Scene::new();
    let (root, _) = place(&mut scene, &path);
    let notes = logs::during(|| drop(project.apply(&mut scene, root, "floor").unwrap()));
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(notes[0].contains("mostly upright"), "{notes:?}");
}
