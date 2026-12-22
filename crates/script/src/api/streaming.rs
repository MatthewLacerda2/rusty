//! World streaming from Lua: `Open` a manifest, `SetSource` and `SetRange` what it streams
//! around, `GetLoaded` the pieces held, and `Close` it. The bindings hold no logic: every
//! refusal is the resource's own error, raised to the script.
use super::{put, Reg};
use crate::api::entity_arg::EntityArg;
use crate::api::ApiCell;
use rusty_scene::streaming::Streaming;
use rusty_scene::Scene;
use std::path::Path;

pub fn register(
    lua: &mlua::Lua,
    scene: ApiCell<Scene>,
    scene_path: ApiCell<Option<String>>,
) -> Reg {
    let t = lua.create_table().map_err(|e| e.to_string())?;
    register_world(lua, &t, scene)?;
    register_pieces(lua, &t, scene, scene_path)?;
    lua.globals().set("Streaming", t).map_err(|e| e.to_string())
}

/// What the world is and what it streams around.
fn register_world(lua: &mlua::Lua, t: &mlua::Table, scene: ApiCell<Scene>) -> Reg {
    put(
        t,
        "Open",
        lua.create_function(move |lua, manifest: String| {
            let scene = scene.get(lua)?;
            // Empty root: paths stay relative, as `Scene.Load` keeps them.
            let opened = Streaming::open(&mut scene.borrow_mut(), Path::new(""), &manifest);
            opened.map_err(err)
        }),
    )?;
    put(
        t,
        "SetSource",
        lua.create_function(move |lua, id: EntityArg| {
            let id = id.live("Streaming", "SetSource")?;
            let scene = scene.get(lua)?;
            let set = Streaming::set_source(&mut scene.borrow_mut(), id);
            set.map_err(err)
        }),
    )?;
    put(
        t,
        "SetRange",
        lua.create_function(move |lua, (load, unload): (f32, f32)| {
            let scene = scene.get(lua)?;
            let set = Streaming::set_range(&mut scene.borrow_mut(), load, unload);
            set.map_err(err)
        }),
    )
}

/// What is loaded now, and closing it all.
fn register_pieces(
    lua: &mlua::Lua,
    t: &mlua::Table,
    scene: ApiCell<Scene>,
    scene_path: ApiCell<Option<String>>,
) -> Reg {
    put(
        t,
        "GetLoaded",
        lua.create_function(move |lua, ()| {
            let scene = scene.get(lua)?;
            let loaded = Streaming::loaded(&scene.borrow());
            loaded.map_err(err)
        }),
    )?;
    put(
        t,
        "Close",
        lua.create_function(move |lua, ()| {
            let (scene, active) = (scene.get(lua)?, scene_path.get(lua)?);
            let closed = Streaming::close(&mut scene.borrow_mut()).map_err(err)?;
            // As the streamer's own step does: an unload that moved the active scene moves it.
            if let Some(now) = closed {
                *active.borrow_mut() = now;
            }
            Ok(())
        }),
    )
}

fn err(message: String) -> mlua::Error {
    mlua::Error::RuntimeError(message)
}
