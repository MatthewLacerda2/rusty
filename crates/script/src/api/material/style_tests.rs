use std::cell::RefCell;
use std::rc::Rc;

use mlua::Lua;

use rusty_scene::Scene;

fn eval<T: mlua::FromLuaMulti>(scene: &Rc<RefCell<Scene>>, script: &str) -> mlua::Result<T> {
    let lua = Lua::new();
    crate::api::attempt(|| {
        super::super::register(&lua, crate::api::bind(&lua, scene)).unwrap();
        lua.load(script).eval()
    })
}

#[test]
fn apply_style_says_what_it_did_and_raises_what_it_refuses() {
    let scene = Rc::new(RefCell::new(Scene::new()));
    let id = scene.borrow_mut().add_entity("Empty".into());
    let shipped = "engine/materials/lived_in.style.json";
    let script = format!(
        r#"local a = Material.ApplyStyle({id}, "{shipped}")
        return a.slots, a.kept, #a.baked, a.reused, #a.missing"#
    );
    let did: (u32, u32, u32, u32, u32) = eval(&scene, &script).unwrap();
    assert_eq!(did, (0, 0, 0, 0, 0), "nothing here to texture");

    let gone = format!(r#"Material.ApplyStyle({id}, "assets/gone.style.json")"#);
    let err = eval::<()>(&scene, &gone).unwrap_err().to_string();
    assert!(err.contains("gone.style.json"), "{err}");
}
