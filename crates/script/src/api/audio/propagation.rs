use mlua::Table;

use super::super::{put, Reg};
use super::groups::err;
use crate::api::ApiCell;
use rusty_audio::{AudioMaestro, Propagation};
use rusty_core::application::Application;
use rusty_edit::authoring::audio::set_sound_propagation;
use rusty_scene::Scene;

fn parse(call: &str, name: &str) -> mlua::Result<Propagation> {
    Propagation::parse(name).ok_or_else(|| {
        err(format!(
            "{call}: unknown mode '{name}' (expected one of {})",
            Propagation::names()
        ))
    })
}

pub(super) fn register_propagation(
    lua: &mlua::Lua,
    table: &Table,
    scene: ApiCell<Scene>,
    audio: ApiCell<AudioMaestro>,
) -> Reg {
    put(
        table,
        "SetPropagation",
        lua.create_function(move |lua, name: String| {
            let mode = parse("Audio.SetPropagation", &name)?;
            audio.get(lua)?.borrow_mut().set_propagation(mode);
            Ok(())
        }),
    )?;
    put(
        table,
        "GetPropagation",
        lua.create_function(move |lua, ()| {
            let scene = &*scene.get(lua)?;
            let scene = scene.borrow();
            let level = scene.sound_propagation;
            let (mut mode, source) = audio.get(lua)?.borrow().propagation_of(level);
            let baked = scene.sound_paths_sets().iter().any(|(_, p)| p.is_some());
            if mode == Propagation::Paths && !baked {
                mode = Propagation::Simple;
            }
            Ok((mode.name(), source.name()))
        }),
    )?;
    register_level(lua, table, scene, audio)
}

fn register_level(
    lua: &mlua::Lua,
    table: &Table,
    scene: ApiCell<Scene>,
    audio: ApiCell<AudioMaestro>,
) -> Reg {
    put(
        table,
        "SetScenePropagation",
        lua.create_function(move |lua, name: Option<String>| {
            let mode = name.map(|n| parse("Audio.SetScenePropagation", &n));
            let mode = mode.transpose()?;
            set_sound_propagation(&mut scene.get(lua)?.borrow_mut(), mode);
            audio.get(lua)?.borrow_mut().set_level_propagation(mode);
            Ok(())
        }),
    )?;
    put(
        table,
        "GetScenePropagation",
        lua.create_function(move |lua, ()| {
            Ok(scene.get(lua)?.borrow().sound_propagation.map(|m| m.name()))
        }),
    )
}

pub(super) fn register_default(lua: &mlua::Lua, table: &Table, app: ApiCell<Application>) -> Reg {
    put(
        table,
        "SetDefaultPropagation",
        lua.create_function(move |lua, name: String| {
            let mode = parse("Audio.SetDefaultPropagation", &name)?;
            app.get(lua)?
                .borrow_mut()
                .set_propagation(mode)
                .map_err(|e| err(format!("SetDefaultPropagation: {e}")))
        }),
    )?;
    put(
        table,
        "GetDefaultPropagation",
        lua.create_function(move |lua, ()| {
            Ok(app.get(lua)?.borrow().audio_settings().propagation.name())
        }),
    )
}
