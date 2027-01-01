//! Getters return a neutral default without a zone; setters are then no-ops.

use std::cell::RefCell;

use glam::Vec3;
use mlua::Lua;

use super::{put, Reg};
use crate::api::entity_arg::EntityArg;
use crate::api::ApiCell;
use rusty_components::SoundZoneComponent as Zone;
use rusty_edit::authoring::audio::sound_zone as ops;
use rusty_scene::Scene;

fn get(scene: &RefCell<Scene>, id: u32) -> Option<Zone> {
    scene.borrow().world.sound_zone(id).map(|z| z.clone())
}

fn write(scene: &RefCell<Scene>, id: u32, op: impl FnOnce(&mut Zone)) {
    if let Some(mut z) = scene.borrow_mut().world.sound_zone_mut(id) {
        op(&mut z);
    }
}

pub fn register(lua: &Lua, scene: ApiCell<Scene>) -> Reg {
    let t = lua.create_table().map_err(|e| e.to_string())?;
    type Field = (fn(&Zone) -> Vec3, fn(&mut Zone, Vec3));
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
            let id = id.live("SoundZone", &verb)?;
            write(&*scene.get(lua)?, id, |zone| set(zone, Vec3::new(x, y, z)));
            Ok(())
        });
        put(&t, &format!("Set{name}"), f)?;
    }
    let f = lua.create_function(move |lua, id: EntityArg| {
        Ok(get(&*scene.get(lua)?, id.read()).is_some_and(|z| z.active))
    });
    put(&t, "GetActive", f)?;
    let f = lua.create_function(move |lua, (id, on): (EntityArg, bool)| {
        let id = id.live("SoundZone", "SetActive")?;
        write(&*scene.get(lua)?, id, |z| ops::set_active(z, on));
        Ok(())
    });
    put(&t, "SetActive", f)?;
    lua.globals().set("SoundZone", t).map_err(|e| e.to_string())
}

#[cfg(test)]
#[path = "sound_zone_tests.rs"]
mod tests;
