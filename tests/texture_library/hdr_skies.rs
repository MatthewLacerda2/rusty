//! A library sky baked to `.hdr` through `Texture.Bake`, and set: the sun or moon drawn at its
//! radiance, about its real size.

use std::cell::RefCell;
use std::rc::Rc;

use mlua::Lua;
use rusty::scene::Scene;
use rusty::script::api::bind;

#[test]
fn a_library_sky_bakes_to_hdr_and_is_set() {
    let lua = Lua::new();
    let scene = Rc::new(RefCell::new(Scene::new()));
    rusty::script::api::texture::register(&lua).unwrap();
    rusty::script::api::lighting::register(&lua, bind(&lua, &scene)).unwrap();
    for (name, least) in [("afternoon", 10000.0), ("night", 2.0)] {
        let path = crate::temp::lua_path(&format!("rusty_library_sky_{name}.hdr"));
        let script = format!(
            r#"Lighting.SetSkybox(Texture.Bake({{ size = {{1024, 512}}, nodes = {{ {{
              id = "s", op = "graph",
              path = "engine/textures/library/skies/sky_{name}.graph.json",
              params = {{ cloud_cover = 0 }} }} }} }}, "{path}", "base_color"))"#
        );
        crate::lua::attempt(|| lua.load(&script).exec()).unwrap();
        assert_eq!(scene.borrow().skybox_path, path);
        let sky = image::open(&path).expect("the sky decodes").into_rgb32f();
        // A disc 0.53° across is one or two of this bake's 0.35° texels.
        let lit = sky.pixels().filter(|p| p.0[1] > least).count();
        assert!((1..=6).contains(&lit), "{name}: {lit} texels above {least}");
    }
}
