use std::cell::RefCell;
use std::rc::Rc;

use mlua::Lua;

use rusty_scene::create::{create_entity, Primitive};
use rusty_scene::Scene;

#[test]
fn a_ray_mesh_and_its_colour_are_set_read_and_cleared() {
    let scene = Rc::new(RefCell::new(Scene::new()));
    let id = create_entity(&mut scene.borrow_mut(), "Tree", Some(Primitive::Box));
    let lua = Lua::new();
    super::super::register(&lua, crate::api::bind(&lua, &scene)).unwrap();
    type Read = (Option<String>, f32, f32, f32);
    let run = |code: &str| -> Read {
        let read = "return Mesh.GetRayMesh(id), Mesh.GetRayMeshColor(id)";
        let line = format!("local id = {id} {code} {read}");
        lua.load(line).eval().unwrap()
    };
    assert_eq!(run(""), (None, 1.0, 1.0, 1.0));
    let set = "Mesh.SetRayMesh(id, 'Sphere') Mesh.SetRayMeshColor(id, 0.5, -1, 7)";
    let worn = Some("Sphere".to_string());
    assert_eq!(run(set), (worn.clone(), 0.5, 0.0, 1.0), "held to 0..1");
    let bad = "Mesh.SetRayMeshColor(id, 0/0, 0, 1)";
    assert_eq!(run(bad), (worn, 0.5, 0.0, 1.0), "NaN changes nothing");
    assert_eq!(run("Mesh.SetRayMesh(id)").0, None);
}
