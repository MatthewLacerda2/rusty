mod by_hand;
mod far;
mod fixture;
mod marks;
mod reuse;
mod whole;

use fixture::{exists, place, said, worn, Project};
use rusty_scene::Scene;
use rusty_test_support::logs;
use serde_json::json;

#[test]
fn one_call_textures_a_building_and_another_style_textures_it_again() {
    let project = Project::new("one_call");
    let path = project.house("house");
    let mut scene = Scene::new();
    let (root, body) = place(&mut scene, &path);
    let first = project.apply(&mut scene, root, "old").unwrap();
    let wall = worn(&scene, body)[0].clone();
    assert!(wall.starts_with("old.brick.broad."), "{wall}");
    assert_eq!(worn(&scene, body)[1..], ["old.metal.fine.0", "::pane"]);
    assert_eq!((first.slots, first.kept, first.baked.len()), (2, 0, 3));
    let asset = &scene.materials[&wall];
    assert_eq!(asset.tiling, [0.25; 2], "4 m to a repeat");
    let map = asset.base_color_map.as_ref().unwrap().to_string();
    assert!(map.ends_with(&format!("{wall}_base_color.png")), "{map}");
    assert!(exists(&project.maps(), &format!("{wall}_base_color.png")));

    project.apply(&mut scene, root, "new").unwrap();
    assert_eq!(worn(&scene, body)[0], wall.replace("old", "new"));
    let left = scene.materials.keys().filter(|k| k.starts_with("old."));
    assert_eq!(left.count(), 0, "nothing wears the first style now");
}

#[test]
fn the_same_style_twice_changes_nothing() {
    let project = Project::new("twice");
    let mut scene = Scene::new();
    let (root, body) = place(&mut scene, &project.house("house"));
    project.apply(&mut scene, root, "old").unwrap();
    let key = worn(&scene, body)[0].clone();
    scene.materials.get_mut(&key).unwrap().roughness = 0.7;
    let before = crate::serialize::to_scene_data(&scene);
    let was = scene.materials.revision();
    let again = project.apply(&mut scene, root, "old").unwrap();
    assert_eq!((again.baked.len(), again.reused), (0, 3));
    assert_eq!(scene.materials.revision(), was, "no material was written");
    let after = crate::serialize::to_scene_data(&scene);
    let json = |data| serde_json::to_value(data).unwrap();
    assert_eq!(json(after), json(before));
}

#[test]
fn a_surface_the_style_lacks_is_white_and_named() {
    let project = Project::new("missing");
    let marble = (said("steps", "marble"), [2.0, 2.0]);
    let silent = (json!({ "name": "odd" }), [2.0, 2.0]);
    let brick = (said("wall", "brick"), [2.0, 2.0]);
    let path = project.model("bank", &[marble, silent, brick]);
    let mut scene = Scene::new();
    let (root, body) = place(&mut scene, &path);
    let mut applied = None;
    let notes = logs::during(|| applied = project.apply(&mut scene, root, "old").ok());
    let applied = applied.unwrap();
    assert_eq!(Vec::from_iter(applied.missing), ["marble"]);
    let keys = worn(&scene, body);
    assert_eq!(keys[..2], ["old.marble.missing.0", "old.unnamed.missing.0"]);
    assert_eq!(scene.materials[&keys[0]], Default::default());
    for named in ["\"marble\"", "\"odd\""] {
        let one = |n: &&String| n.contains(named) && n.contains("bank.gltf");
        assert_eq!(notes.iter().filter(one).count(), 1, "{named} in {notes:?}");
    }
    // An edit to a white material stays, the style applied again.
    scene.materials.get_mut(&keys[0]).unwrap().base_color = [0.5; 3];
    project.apply(&mut scene, root, "old").unwrap();
    assert_eq!(worn(&scene, body)[0], keys[0]);
    assert_eq!(scene.materials[&keys[0]].base_color, [0.5; 3]);
    // Once the style has it, the white goes.
    let mut style = std::fs::read_to_string(project.root.join("old.style.json")).unwrap();
    style = style.replace("\"glass\"", "\"marble\"");
    project.write("old.style.json", &style);
    project.apply(&mut scene, root, "old").unwrap();
    assert_eq!(
        worn(&scene, body)[0],
        "::steps",
        "kept as the model made it"
    );
}

#[test]
fn a_model_that_says_nothing_goes_by_name_or_is_left_alone() {
    let project = Project::new("by_name");
    let plain = |name: &str| (json!({ "name": name }), [2.0, 2.0]);
    let path = project.model("old_house", &[plain("facade")]);
    let mut scene = Scene::new();
    let (root, body) = place(&mut scene, &path);
    let notes = logs::during(|| {
        let applied = project.apply(&mut scene, root, "old").unwrap();
        assert_eq!((applied.slots, applied.baked.len()), (0, 0));
    });
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert_eq!(worn(&scene, body), ["::facade"]);

    let mut named: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(project.root.join("old.style.json")).unwrap(),
    )
    .unwrap();
    named["names"] = json!({ "facade": "brick" });
    project.write("named.style.json", &named.to_string());
    project.apply(&mut scene, root, "named").unwrap();
    assert!(worn(&scene, body)[0].starts_with("named.brick.broad."));
    // What the last style says of it is what shows.
    project.apply(&mut scene, root, "old").unwrap();
    assert_eq!(worn(&scene, body), ["::facade"]);
}

#[test]
fn a_bad_style_changes_nothing() {
    let project = Project::new("bad");
    let mut scene = Scene::new();
    let (root, body) = place(&mut scene, &project.house("house"));
    project.write(
        "bad.style.json",
        r#"{ "wear": 0.2, "surfaces": { "brick": {} } }"#,
    );
    let was = scene.materials.revision();
    assert!(project.apply(&mut scene, root, "bad").is_err());
    assert!(project.apply(&mut scene, 9999, "old").is_err(), "no entity");
    // A set that cannot be written, found only after the file has passed.
    std::fs::create_dir_all(project.root.join("assets")).unwrap();
    std::fs::write(project.maps(), "a file where the folder goes").unwrap();
    assert!(project.apply(&mut scene, root, "old").is_err());
    assert_eq!(worn(&scene, body), ["::wall", "::frame", "::pane"]);
    assert_eq!(scene.materials.revision(), was);
}
