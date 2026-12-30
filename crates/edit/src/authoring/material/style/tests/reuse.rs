use rusty_scene::Scene;

use super::fixture::{exists, place, worn, Project};
use crate::authoring::material::{bake_maps, rebake_maps};

#[test]
fn a_set_is_baked_once_and_shared_by_models_scenes_and_runs() {
    let project = Project::new("shared");
    // One variant each, so that two models meet.
    let text = std::fs::read_to_string(project.root.join("old.style.json")).unwrap();
    let text = text.replace("\"colors\"", "\"variants\":1,\"colors\"");
    project.write("old.style.json", &text);
    let mut scene = Scene::new();
    let (a, a_body) = place(&mut scene, &project.house("a"));
    let (b, b_body) = place(&mut scene, &project.house("b"));
    assert_eq!(project.apply(&mut scene, a, "old").unwrap().baked.len(), 3);
    let second = project.apply(&mut scene, b, "old").unwrap();
    assert_eq!((second.baked.len(), second.reused), (0, 3));
    assert_eq!(worn(&scene, a_body)[..2], worn(&scene, b_body)[..2]);

    let mut later = Scene::new();
    let (c, c_body) = place(&mut later, &project.house("a"));
    let third = project.apply(&mut later, c, "old").unwrap();
    assert_eq!((third.baked.len(), third.reused), (0, 3));
    let key = &worn(&later, c_body)[0];
    assert_eq!(later.materials[key], scene.materials[key]);
}

#[test]
fn a_changed_recipe_graph_or_file_bakes_again() {
    let project = Project::new("changed");
    let mut scene = Scene::new();
    let (root, body) = place(&mut scene, &project.house("house"));
    let baked = |scene: &mut Scene| {
        let applied = project.apply(scene, root, "old").unwrap();
        applied.baked.len()
    };
    assert_eq!(baked(&mut scene), 3, "two sets and the marks");
    let edit = |file: &str, from: &str, to: &str| {
        let text = std::fs::read_to_string(project.root.join(file)).unwrap();
        assert!(text.contains(from), "{from}");
        project.write(file, &text.replace(from, to));
    };
    edit("old.style.json", "#202020", "#212121");
    assert_eq!(baked(&mut scene), 1, "the metal's colour");
    let metal = scene.materials["old.metal.fine.0"].maps_recipe.clone();
    let recipe = serde_json::to_string(&metal).unwrap();
    assert!(recipe.contains("#212121"), "{recipe}");
    edit("flat.graph.json", "\"c\"", "\"d\"");
    assert_eq!(baked(&mut scene), 2, "the graph both read");
    let wall = worn(&scene, body)[0].clone();
    std::fs::remove_file(project.maps().join(format!("{wall}_base_color.png"))).unwrap();
    assert_eq!(baked(&mut scene), 1, "a map that is gone");
    // A rebake by hand at another size is no longer the style's set.
    let (root_dir, dir) = (&project.root, &project.maps());
    rebake_maps(&mut scene.materials, &wall, Some(512), root_dir, dir).unwrap();
    assert!(!exists(dir, &format!("{wall}.baked")));
    assert_eq!(baked(&mut scene), 1);
    assert_eq!(baked(&mut scene), 0);
}

#[test]
fn a_copy_under_another_name_keeps_its_look_when_the_style_changes() {
    let project = Project::new("pinned");
    let mut scene = Scene::new();
    let (root, body) = place(&mut scene, &project.house("house"));
    project.apply(&mut scene, root, "old").unwrap();
    let key = worn(&scene, body)[0].clone();
    let mut copy = scene.materials[&key].clone();
    copy.normal_map = Some("by_hand.png".into());
    bake_maps(&mut copy, "my_brick", &project.root, &project.maps()).unwrap();
    let map = copy.base_color_map.as_ref().unwrap().to_string();
    assert!(map.ends_with("/my_brick_base_color.png"), "{map}");
    assert_eq!(copy.normal_map, Some("by_hand.png".into()));

    let bytes = |name: &str| {
        let file = project.maps().join(format!("{name}_base_color.png"));
        std::fs::read(file).unwrap()
    };
    let (pinned, was) = (bytes("my_brick"), bytes(&key));
    assert_eq!(pinned, was);
    let style = std::fs::read_to_string(project.root.join("old.style.json")).unwrap();
    let style = style
        .replace("#803020", "#208030")
        .replace("#604030", "#208030");
    project.write("old.style.json", &style);
    project.apply(&mut scene, root, "old").unwrap();
    assert_ne!(bytes(&key), was);
    assert_eq!(bytes("my_brick"), pinned);
}
