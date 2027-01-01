//! Getters return a neutral default without a portal; setters are then no-ops.

use std::cell::RefCell;

use glam::Vec3;
use mlua::Lua;

use super::{put, Reg};
use crate::api::entity_arg::EntityArg;
use crate::api::ApiCell;
use rusty_components::AudioPortalComponent as Portal;
use rusty_edit::authoring::audio::portal as ops;
use rusty_scene::Scene;

fn get(scene: &RefCell<Scene>, id: u32) -> Option<Portal> {
    scene.borrow().world.audio_portal(id).map(|z| z.clone())
}

fn write(scene: &RefCell<Scene>, id: u32, op: impl FnOnce(&mut Portal)) {
    if let Some(mut z) = scene.borrow_mut().world.audio_portal_mut(id) {
        op(&mut z);
    }
}

pub fn register(lua: &Lua, scene: ApiCell<Scene>) -> Reg {
    let t = lua.create_table().map_err(|e| e.to_string())?;
    type Field = (fn(&Portal) -> Vec3, fn(&mut Portal, Vec3));
    let fields: [(&str, Field); 2] = [
        ("Center", (|z| z.center, ops::set_center)),
        ("Size", (|z| z.size, ops::set_size)),
    ];
    for (name, (read, set)) in fields {
        let f = lua.create_function(move |lua, id: EntityArg| {
            let v = get(&*scene.get(lua)?, id.read()).map_or(Vec3::ZERO, |z| read(&z));
            Ok((v.x, v.y, v.z))
        });
        put(&t, &format!("Get{name}"), f)?;
        let verb = format!("Set{name}");
        let f = lua.create_function(move |lua, (id, x, y, z): (EntityArg, f32, f32, f32)| {
            let id = id.live("AudioPortal", &verb)?;
            write(&*scene.get(lua)?, id, |p| set(p, Vec3::new(x, y, z)));
            Ok(())
        });
        put(&t, &format!("Set{name}"), f)?;
    }
    let f = lua.create_function(move |lua, id: EntityArg| {
        Ok(get(&*scene.get(lua)?, id.read()).is_some_and(|z| z.open))
    });
    put(&t, "GetOpen", f)?;
    let f = lua.create_function(move |lua, (id, on): (EntityArg, bool)| {
        let id = id.live("AudioPortal", "SetOpen")?;
        write(&*scene.get(lua)?, id, |z| ops::set_open(z, on));
        Ok(())
    });
    put(&t, "SetOpen", f)?;
    lua.globals()
        .set("AudioPortal", t)
        .map_err(|e| e.to_string())
}

#[cfg(test)]
#[path = "audio_portal_tests.rs"]
mod tests;
