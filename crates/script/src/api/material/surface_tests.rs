use std::cell::RefCell;
use std::rc::Rc;

use mlua::Lua;

use crate::api::bind;
use rusty_components::BlendMode;
use rusty_scene::Scene;

fn eval<T: mlua::FromLuaMulti>(scene: &Rc<RefCell<Scene>>, script: &str) -> mlua::Result<T> {
    let lua = Lua::new();
    crate::api::attempt(|| {
        super::super::register(&lua, bind(&lua, scene)).map_err(mlua::Error::RuntimeError)?;
        lua.load(script).eval()
    })
}

#[test]
fn a_material_ignores_the_meshs_colours_until_a_call_or_a_recipe_asks() {
    let scene = Rc::new(RefCell::new(Scene::new()));
    let id = scene.borrow_mut().add_entity("E".into());
    let script = format!(
        r#"Material.SetRoughness({id}, 0.5)
           local before = Material.GetVertexColors({id})
           Material.SetVertexColors({id}, true)
           Material.DefineAsset("painted", {{ vertex_colors = true }})
           return before, Material.GetVertexColors({id})"#
    );
    assert_eq!(
        eval::<(bool, bool)>(&scene, &script).unwrap(),
        (false, true)
    );
    assert!(scene.borrow().materials["painted"].vertex_colors);
}

#[test]
fn every_field_sets_and_gets_through_lua() {
    let scene = Rc::new(RefCell::new(Scene::new()));
    let id = scene.borrow_mut().add_entity("E".into());
    let (blend, shadows, preserve): (String, bool, bool) = eval(
        &scene,
        &format!(
            r#"Material.SetBlendMode({id}, "additive")
               Material.SetReceiveShadows({id}, false)
               return Material.GetBlendMode({id}), Material.GetReceiveShadows({id}),
                      Material.GetPreserveSpecular({id})"#
        ),
    )
    .unwrap();
    assert_eq!(
        (blend.as_str(), shadows, preserve),
        ("Additive", false, true)
    );
    let scene = scene.borrow();
    let key = scene.world.material(id).unwrap().first().to_string();
    assert_eq!(scene.materials[&key].blend_mode, BlendMode::Additive);
}

#[test]
fn a_bad_value_is_a_lua_error_naming_what_the_field_takes() {
    let scene = Rc::new(RefCell::new(Scene::new()));
    let id = scene.borrow_mut().add_entity("E".into());
    let err = eval::<()>(&scene, &format!(r#"Material.SetBlendMode({id}, "glow")"#));
    assert!(err.unwrap_err().to_string().contains("Premultiply"));
    let err = eval::<()>(&scene, &format!(r#"Material.SetReceiveShadows({id}, 1)"#));
    assert!(err.unwrap_err().to_string().contains("receive_shadows"));
}

#[test]
fn a_getter_on_an_entity_without_a_material_is_nil() {
    let scene = Rc::new(RefCell::new(Scene::new()));
    let id = scene.borrow_mut().add_entity("E".into());
    let got: Option<String> = eval(&scene, &format!("return Material.GetBlendMode({id})")).unwrap();
    assert_eq!(got, None);
}

#[test]
fn a_recipe_carries_the_surface_keys_and_refuses_a_bad_one() {
    let scene = Rc::new(RefCell::new(Scene::new()));
    eval::<()>(
        &scene,
        r#"Material.DefineAsset("water", { render_mode = "Transparent",
            blend_mode = "Premultiply", receive_shadows = false })"#,
    )
    .unwrap();
    let m = scene.borrow().materials["water"].clone();
    assert_eq!(m.blend_mode, BlendMode::Premultiply);
    assert!(!m.receive_shadows);
    let err = eval::<()>(&scene, r#"Material.DefineAsset("bad", { blend_mode = 3 })"#);
    assert!(err.unwrap_err().to_string().contains("blend_mode"));
    assert!(
        !scene.borrow().materials.contains_key("bad"),
        "nothing defined"
    );
}

#[test]
fn map_coordinates_take_pairs_by_position_or_name() {
    let scene = Rc::new(RefCell::new(Scene::new()));
    let id = scene.borrow_mut().add_entity("E".into());
    let (x, y, mode): (f32, f32, String) = eval(
        &scene,
        &format!(
            r#"Material.SetTiling({id}, {{x = 4, y = 2}})
               Material.SetOffset({id}, {{0.5, 0.25}})
               Material.SetUvMapping({id}, "triplanar")
               local t = Material.GetTiling({id})
               return t[1], t[2], Material.GetUvMapping({id})"#
        ),
    )
    .unwrap();
    assert_eq!((x, y, mode.as_str()), (4.0, 2.0, "Triplanar"));
    let err = eval::<()>(&scene, &format!("Material.SetOffset({id}, {{1}})"));
    assert!(err.unwrap_err().to_string().contains("offset"));
    eval::<()>(
        &scene,
        r#"Material.DefineAsset("floor", { tiling = {x = 8, y = 8}, offset = {1, 0},
            uv_mapping = "Planar", world_size = 2 })"#,
    )
    .unwrap();
    let c = scene.borrow().materials["floor"].clone();
    assert_eq!(
        (c.tiling, c.offset, c.world_size),
        ([8.0; 2], [1.0, 0.0], 2.0)
    );
}

#[test]
fn a_nested_detail_table_refuses_a_typo_and_reads_back_clamped() {
    let scene = Rc::new(RefCell::new(Scene::new()));
    let typo = r#"Material.DefineAsset("rug", { detail = { tilling = {8, 8} } })"#;
    let err = eval::<()>(&scene, typo).unwrap_err().to_string();
    assert!(err.contains("tilling"), "{err}");
    eval::<()>(
        &scene,
        r#"Material.DefineAsset("rug", { detail = { map = "d.png", albedo_scale = 9 } })"#,
    )
    .unwrap();
    let detail = scene.borrow().materials["rug"].detail.clone().unwrap();
    assert_eq!(detail.albedo_scale, 2.0, "the GPU's clamp, read back");
}

#[test]
fn the_height_map_and_its_scale_set_through_lua_and_a_recipe() {
    let scene = Rc::new(RefCell::new(Scene::new()));
    let id = scene.borrow_mut().add_entity("E".into());
    let scale: f32 = eval(
        &scene,
        &format!(
            r#"Material.SetHeightMap({id}, "h.png") Material.SetHeightScale({id}, 9)
               Material.DefineAsset("bricks", {{ height_map = "b.png", height_scale = 0.05 }})
               return Material.GetHeightScale({id})"#
        ),
    )
    .unwrap();
    assert_eq!(scale, 0.2, "clamped to the row's range");
    let sc = scene.borrow();
    let bricks = &sc.materials["bricks"];
    let named = bricks.height_map.as_ref().map(|p| p.to_string());
    assert_eq!(
        (named.as_deref(), bricks.height_scale),
        (Some("b.png"), 0.05)
    );
    let key = sc.world.material(id).unwrap().first().to_string();
    let own = sc.materials[&key]
        .height_map
        .as_ref()
        .map(|p| p.to_string());
    assert_eq!(own.as_deref(), Some("h.png"));
}
