use std::cell::RefCell;
use std::rc::Rc;

use mlua::Lua;

use super::register;
use crate::api::bind;
use rusty_components::SoundZoneComponent;
use rusty_scene::Scene;

#[test]
fn setters_write_through_the_shared_ops_and_getters_read_back() {
    let mut scene = Scene::new();
    let id = scene.add_entity("hall".to_string());
    let zone = Some(SoundZoneComponent::default());
    scene.world.set_sound_zone(id, zone);
    let bare = scene.add_entity("bare".to_string());
    let scene = Rc::new(RefCell::new(scene));
    let lua = Lua::new();
    crate::api::attempt(|| {
        register(&lua, bind(&lua, &scene)).unwrap();
        lua.globals().set("id", id)?;
        lua.globals().set("bare", bare)?;
        lua.load(
            "SoundZone.SetCenter(id, 1, 0, 2)
             SoundZone.SetSize(id, 6, -1, 2)
             SoundZone.SetActive(id, false)
             SoundZone.SetSize(bare, 1, 1, 1)",
        )
        .exec()?;
        type Three = (f32, f32, f32);
        let center: Three = lua.load("return SoundZone.GetCenter(id)").eval()?;
        assert_eq!(center, (1.0, 0.0, 2.0));
        let size: Three = lua.load("return SoundZone.GetSize(id)").eval()?;
        assert_eq!(size, (6.0, 1e-3, 2.0), "sizes stay positive");
        let on: (bool, bool) = lua
            .load("return SoundZone.GetActive(id), SoundZone.GetActive(bare)")
            .eval()?;
        assert_eq!(on, (false, false));
        let none: Three = lua.load("return SoundZone.GetSize(bare)").eval()?;
        assert_eq!(none, (0.0, 0.0, 0.0));
        Ok(())
    })
    .unwrap();
    let world = &scene.borrow().world;
    assert!(world.sound_zone(bare).is_none(), "setters never attach");
}
