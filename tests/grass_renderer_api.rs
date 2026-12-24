use std::cell::RefCell;
use std::rc::Rc;

use crate::lua::eval;
use mlua::Lua;
use rusty::components::GrassRendererComponent;
use rusty::scene::Scene;
use rusty::script::api::bind;

fn grown() -> (Scene, u32) {
    let mut scene = Scene::new();
    let id = scene.add_entity("Ground".to_string());
    let grass = GrassRendererComponent::default();
    scene.world.set_grass_renderer(id, Some(grass));
    (scene, id)
}

fn with_api(scene: Scene, f: impl FnOnce(&Lua)) -> Scene {
    let scene = Rc::new(RefCell::new(scene));
    let lua = Lua::new();
    rusty::script::api::grass_renderer::register(&lua, bind(&lua, &scene)).unwrap();
    f(&lua);
    drop(lua);
    let scene = Rc::try_unwrap(scene).unwrap_or_else(|_| panic!("the API holds the scene"));
    scene.into_inner()
}

#[test]
fn setters_write_through_and_getters_read_back() {
    let (scene, id) = grown();
    with_api(scene, |lua| {
        let set = format!(
            "local g = GrassRenderer
             g.SetMesh({id}, 'tuft') g.SetMaterial({id}, 'blades') g.SetDensity({id}, 1e9)
             g.SetSeed({id}, 9) g.SetSize({id}, 0.5) g.SetSizeVariation({id}, 0.25)
             g.SetMaxSlope({id}, -4) g.SetMask({id}, 'Texture') g.SetMaskMap({id}, 'm.png')
             g.SetDrawDistance({id}, 64) g.SetCastShadows({id}, true)"
        );
        lua.load(set).exec().unwrap();
        let get = format!(
            "local g = GrassRenderer
             return g.GetMesh({id}), g.GetMaterial({id}), g.GetDensity({id}), g.GetSeed({id}),
             g.GetSize({id}), g.GetSizeVariation({id}), g.GetMaxSlope({id}), g.GetMask({id}),
             g.GetMaskMap({id}), g.GetDrawDistance({id}), g.GetCastShadows({id})"
        );
        let expected = "String(\"tuft\"), String(\"blades\"), Number(100), Integer(9), \
                        Number(0.5), Number(0.25), Number(0), String(\"Texture\"), \
                        String(\"m.png\"), Number(64), Boolean(true)";
        assert_eq!(eval(lua, &get), expected);
        let clear = format!("GrassRenderer.SetMesh({id}) return GrassRenderer.GetMesh({id})");
        assert_eq!(eval(lua, &clear), "Nil");
        let wrong = format!("GrassRenderer.SetMask({id}, 'Alpha')");
        let said = lua.load(wrong).exec().unwrap_err().to_string();
        assert!(said.contains("unknown mask 'Alpha'"), "{said}");
    });
}

#[test]
fn an_entity_without_one_reads_nil_and_refuses_a_write() {
    let mut scene = Scene::new();
    let id = scene.add_entity("Bare".to_string());
    with_api(scene, |lua| {
        let read = format!("return GrassRenderer.GetDensity({id}), GrassRenderer.GetMask({id})");
        assert_eq!(eval(lua, &read), "Nil, Nil");
        let write = lua.load(format!("GrassRenderer.SetDensity({id}, 3)"));
        let said = write.exec().unwrap_err().to_string();
        assert!(said.contains("has no GrassRenderer"), "{said}");
    });
}
