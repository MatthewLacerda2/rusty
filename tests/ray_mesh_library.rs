//! A mesh's ray mesh is a library entry like any other's: saved, renamed, refused a delete.

use rusty::components::mesh::MeshData;
use rusty::scene::create::{create_entity, Primitive};
use rusty::scene::Scene;

fn blob(tall: f32) -> MeshData {
    MeshData {
        positions: vec![[0.0; 3], [1.0, 0.0, 0.0], [0.0, tall, 0.0]],
        indices: vec![0, 1, 2],
        ..Default::default()
    }
}

fn tree(tall: f32) -> (Scene, u32) {
    let mut scene = Scene::new();
    let id = create_entity(&mut scene, "Tree", Some(Primitive::Box));
    scene.define_mesh("blob", blob(tall)).unwrap();
    let mut mesh = scene.world.mesh_mut(id).unwrap();
    mesh.ray_mesh = Some("blob".into());
    mesh.ray_mesh_color = [0.25, 0.5, 0.125];
    drop(mesh);
    (scene, id)
}

fn saved(scene: &Scene, tag: &str) -> String {
    let name = format!("ray_mesh_{tag}_{}.scene", std::process::id());
    let path = crate::temp::dir().join(name).to_string_lossy().into_owned();
    rusty::edit::save_to_file(scene, &path).unwrap();
    path
}

fn named(scene: &Scene, id: u32) -> Option<String> {
    scene.world.mesh(id).unwrap().ray_mesh.clone()
}

#[test]
fn a_save_holds_the_name_the_colour_and_the_library_entry() {
    let (scene, id) = tree(1.0);
    let path = saved(&scene, "save");
    let text = std::fs::read_to_string(&path).unwrap();
    // A file's colour out of an albedo's range is held on load.
    std::fs::write(&path, text.replace("0.125", "7.5")).unwrap();
    let mut loaded = Scene::new();
    rusty::edit::load_from_file(&mut loaded, &path).unwrap();
    let _ = std::fs::remove_file(&path);
    assert_eq!(named(&loaded, id).as_deref(), Some("blob"));
    let color = loaded.world.mesh(id).unwrap().ray_mesh_color;
    assert_eq!(color, [0.25, 0.5, 1.0]);
    assert!(loaded.meshes.contains_key("blob"));
}

#[test]
fn it_is_in_use_until_forced_off_and_the_drawn_mesh_stays() {
    let (mut scene, id) = tree(1.0);
    assert_eq!(scene.mesh_users("blob"), vec![id]);
    assert!(scene.delete_mesh("blob", false).is_err());
    scene.delete_mesh("blob", true).unwrap();
    assert_eq!(named(&scene, id), None);
    assert!(!scene.world.mesh(id).unwrap().vertices.is_empty());
}

#[test]
fn a_new_shared_mesh_keeps_it() {
    let (mut scene, id) = tree(1.0);
    rusty::edit::mesh::set_shared_mesh(&mut scene, id, "Sphere").unwrap();
    assert_eq!(named(&scene, id).as_deref(), Some("blob"));
    let color = scene.world.mesh(id).unwrap().ray_mesh_color;
    assert_eq!(color, [0.25, 0.5, 0.125]);
}

#[test]
fn a_scene_joined_beside_one_with_the_same_name_keeps_its_own() {
    let path = saved(&tree(2.0).0, "beside");
    let (mut scene, _) = tree(1.0);
    rusty::edit::scenes::load_additive(&mut scene, None, &path).unwrap();
    let _ = std::fs::remove_file(&path);
    let ids = scene.world.ids_with_mesh();
    let tall = ids.iter().map(|&id| {
        let name = named(&scene, id).unwrap();
        scene.meshes[&name].data.positions[2][1]
    });
    assert_eq!(tall.collect::<Vec<_>>(), [1.0, 2.0]);
}

#[test]
fn a_prefab_refuses_a_scene_mesh_and_keeps_a_primitive() {
    let (mut scene, id) = tree(1.0);
    let path = crate::temp::dir().join(format!("ray_mesh_{}.prefab", std::process::id()));
    let path = path.to_string_lossy().into_owned();
    let refused = rusty::edit::save_prefab(&scene, id, &path).unwrap_err();
    assert!(refused.contains("blob"), "{refused}");
    scene.world.mesh_mut(id).unwrap().ray_mesh = Some("Sphere".into());
    rusty::edit::save_prefab(&scene, id, &path).unwrap();
    let copy = rusty::edit::load_and_instantiate_linked(&mut scene, &path, None).unwrap();
    let _ = std::fs::remove_file(&path);
    assert_eq!(named(&scene, copy).as_deref(), Some("Sphere"));
}
