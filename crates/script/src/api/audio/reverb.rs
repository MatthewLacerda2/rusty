use mlua::Table;

use super::super::reverb_zone::params_table;
use super::super::{put, Reg};
use crate::api::ApiCell;
use rusty_audio::AudioMaestro;
use rusty_edit::authoring::audio::set_room_reverb;
use rusty_scene::Scene;

pub(super) fn register_reverb(
    lua: &mlua::Lua,
    table: &Table,
    scene: ApiCell<Scene>,
    audio: ApiCell<AudioMaestro>,
) -> Reg {
    put(
        table,
        "GetRoomReverb",
        lua.create_function(move |lua, ()| Ok(scene.get(lua)?.borrow().room_reverb)),
    )?;
    put(
        table,
        "SetRoomReverb",
        lua.create_function(move |lua, on: bool| {
            set_room_reverb(&mut scene.get(lua)?.borrow_mut(), on);
            Ok(())
        }),
    )?;
    put(
        table,
        "GetReverbState",
        lua.create_function(move |lua, ()| {
            let state = audio.get(lua)?.borrow().reverb_state();
            let t = params_table(lua, &state.params)?;
            t.set("weight", state.weight)?;
            t.set("zones", state.zones)?;
            t.set("room", state.room)?;
            Ok(t)
        }),
    )
}
