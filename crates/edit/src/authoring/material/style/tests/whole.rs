use glam::Vec3;
use rusty_components::{LodGroupComponent, LodLevel};
use rusty_scene::Scene;
use rusty_test_support::logs;
use serde_json::json;

use super::fixture::{place, said, worn, Project};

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
fn a_wall_far_away_wears_what_it_wears_near() {
    let project = Project::new("lod");
    let mut scene = Scene::new();
    // The coarse level's wall is one narrow face.
    let near = project.model("tower", &[(said("wall", "brick"), [8.0, 8.0])]);
    let (_, near) = place(&mut scene, &near);
    let far = project.model("tower_far", &[(said("wall", "brick"), [0.4, 8.0])]);
    let (_, far) = place(&mut scene, &far);
    // One file holds both levels of a set.
    let shared = scene.world.mesh(near).unwrap().asset_ref.clone();
    scene.world.mesh_mut(far).unwrap().asset_ref = shared;
    let own = crate::authoring::material::keys(&scene.world, near);
    scene.world.material_mut(far).unwrap().materials = own;
    let group = scene.add_entity("Tower".into());
    for id in [near, far] {
        scene.set_parent(id, Some(group)).unwrap();
    }
    let level = |id| LodLevel {
        renderers: vec![id],
        ..LodLevel::default()
    };
    let levels = vec![level(near), level(far)];
    let lods = LodGroupComponent {
        levels,
        ..LodGroupComponent::default()
    };
    scene.world.set_lod_group(group, Some(lods));
    project.apply(&mut scene, group, "old").unwrap();
    assert!(worn(&scene, near)[0].starts_with("old.brick.broad."));
    assert_eq!(worn(&scene, near), worn(&scene, far));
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
