use std::cell::RefCell;

use mlua::{Lua, Table};

use super::{put, Reg};
use crate::api::entity_arg::EntityArg;
use crate::api::ApiCell;
use rusty_components::{LodFadeMode, LodGroupComponent};
use rusty_edit::authoring::rendering::lod_group as ops;
use rusty_scene::Scene;

pub fn register(lua: &Lua, scene: ApiCell<Scene>) -> Reg {
    let t = lua.create_table().map_err(|e| e.to_string())?;
    register_group(lua, &t, scene)?;
    register_levels(lua, &t, scene.clone())?;
    register_fade(lua, &t, scene)?;
    lua.globals().set("LODGroup", t).map_err(|e| e.to_string())
}

fn get(scene: &RefCell<Scene>, id: u32) -> Option<LodGroupComponent> {
    scene.borrow().world.lod_group(id).map(|g| g.clone())
}

fn set<T>(
    scene: &RefCell<Scene>,
    id: u32,
    f: impl FnOnce(&mut LodGroupComponent) -> T,
) -> Option<T> {
    let mut s = scene.borrow_mut();
    let mut g = s.world.lod_group_mut(id)?;
    Some(f(&mut g))
}

fn register_group(lua: &mlua::Lua, t: &Table, scene: ApiCell<Scene>) -> Reg {
    let f = lua.create_function(move |lua, id: EntityArg| {
        Ok(get(&*scene.get(lua)?, id.read()).map_or(0.0, |g| g.size))
    });
    put(t, "GetSize", f)?;
    let f = lua.create_function(move |lua, (id, size): (EntityArg, f32)| {
        let id = id.live("LODGroup", "SetSize")?;
        set(&*scene.get(lua)?, id, |g| ops::set_size(g, size));
        Ok(())
    });
    put(t, "SetSize", f)?;
    let f = lua.create_function(move |lua, id: EntityArg| {
        Ok(get(&*scene.get(lua)?, id.read()).map_or(0, |g| g.levels.len()))
    });
    put(t, "GetLevelCount", f)?;
    let f = lua.create_function(move |lua, id: EntityArg| {
        let id = id.live("LODGroup", "AddLevel")?;
        Ok(set(&*scene.get(lua)?, id, ops::add_level))
    });
    put(t, "AddLevel", f)?;
    let f = lua.create_function(move |lua, (id, level): (EntityArg, usize)| {
        let id = id.live("LODGroup", "RemoveLevel")?;
        set(&*scene.get(lua)?, id, |g| ops::remove_level(g, level));
        Ok(())
    });
    put(t, "RemoveLevel", f)
}

fn register_levels(lua: &mlua::Lua, t: &Table, scene: ApiCell<Scene>) -> Reg {
    let f = lua.create_function(move |lua, (id, level): (EntityArg, usize)| {
        let g = get(&*scene.get(lua)?, id.read());
        Ok(g.and_then(|g| g.levels.get(level).map(|l| l.screen_height)))
    });
    put(t, "GetLevelHeight", f)?;
    let f = lua.create_function(move |lua, (id, level, h): (EntityArg, usize, f32)| {
        let id = id.live("LODGroup", "SetLevelHeight")?;
        set(&*scene.get(lua)?, id, |g| {
            ops::set_level_height(g, level, h)
        });
        Ok(())
    });
    put(t, "SetLevelHeight", f)?;
    let f = lua.create_function(move |lua, (id, level): (EntityArg, usize)| {
        let g = get(&*scene.get(lua)?, id.read());
        Ok(
            g.and_then(|g| g.levels.get(level).map(|l| l.renderers.clone()))
                .unwrap_or_default(),
        )
    });
    put(t, "GetRenderers", f)?;
    let f = lua.create_function(move |lua, (id, level, ids): (EntityArg, usize, Vec<u32>)| {
        let id = id.live("LODGroup", "SetRenderers")?;
        set(&*scene.get(lua)?, id, |g| ops::set_renderers(g, level, ids));
        Ok(())
    });
    put(t, "SetRenderers", f)
}

fn register_fade(lua: &mlua::Lua, t: &Table, scene: ApiCell<Scene>) -> Reg {
    let f = lua.create_function(move |lua, id: EntityArg| {
        Ok(get(&*scene.get(lua)?, id.read()).map(|g| g.fade_mode.name()))
    });
    put(t, "GetFadeMode", f)?;
    let f = lua.create_function(move |lua, (id, name): (EntityArg, String)| {
        let id = id.live("LODGroup", "SetFadeMode")?;
        let mode = LodFadeMode::parse(&name).ok_or_else(|| {
            let names = LodFadeMode::names();
            mlua::Error::RuntimeError(format!("unknown fade mode '{name}' ({names})"))
        })?;
        set(&*scene.get(lua)?, id, |g| ops::set_fade_mode(g, mode));
        Ok(())
    });
    put(t, "SetFadeMode", f)?;
    let f = lua.create_function(move |lua, (id, level): (EntityArg, usize)| {
        let g = get(&*scene.get(lua)?, id.read());
        Ok(g.and_then(|g| g.levels.get(level).map(|l| l.fade_width)))
    });
    put(t, "GetLevelFadeWidth", f)?;
    let f = lua.create_function(move |lua, (id, level, w): (EntityArg, usize, f32)| {
        let id = id.live("LODGroup", "SetLevelFadeWidth")?;
        set(&*scene.get(lua)?, id, |g| {
            ops::set_level_fade_width(g, level, w)
        });
        Ok(())
    });
    put(t, "SetLevelFadeWidth", f)
}
