use mlua::{Table, Value};

use super::super::{put, Reg};
use super::groups::err;
use crate::api::entity_arg::EntityArg;
use crate::api::ApiCell;
use rusty_audio::{AudioMaestro, OcclusionSettings};
use rusty_edit::authoring::audio::source as audio_ops;
use rusty_scene::Scene;

const KEYS: [&str; 4] = [
    "strength",
    "layer_mask",
    "voices_per_tick",
    "loss_per_metre",
];

fn patched(mut settings: OcclusionSettings, patch: &Table) -> mlua::Result<OcclusionSettings> {
    for pair in patch.clone().pairs::<String, Value>() {
        let (key, value) = pair?;
        let number = |v: Value| -> mlua::Result<f64> {
            match v {
                Value::Integer(i) => Ok(i as f64),
                Value::Number(n) => Ok(n),
                _ => Err(err(format!("occlusion '{key}' must be a number"))),
            }
        };
        match key.as_str() {
            "strength" => settings.strength = number(value)? as f32,
            // `as u32` keeps the low 32 bits, so Lua's negative `~(1 << 8)` is all but layer 8.
            "layer_mask" => match value {
                Value::Integer(i) => settings.layer_mask = i as u32,
                v => settings.layer_mask = number(v)? as u32,
            },
            "voices_per_tick" => settings.voices_per_tick = number(value)? as u32,
            "loss_per_metre" => match number(value)? as f32 {
                v if v.is_finite() => settings.loss_per_metre = v,
                _ => return Err(err(format!("occlusion '{key}' must be finite"))),
            },
            _ => {
                let valid = KEYS.join(", ");
                return Err(err(format!("unknown occlusion setting '{key}' ({valid})")));
            }
        }
    }
    Ok(settings)
}

pub(super) fn register_occlusion(
    lua: &mlua::Lua,
    table: &Table,
    scene: ApiCell<Scene>,
    audio: ApiCell<AudioMaestro>,
) -> Reg {
    put(
        table,
        "SetOcclusionSettings",
        lua.create_function(move |lua, patch: Table| {
            let audio = &*audio.get(lua)?;
            let settings = patched(audio.borrow().occlusion_settings(), &patch)?;
            audio.borrow_mut().set_occlusion_settings(settings);
            Ok(())
        }),
    )?;
    put(
        table,
        "GetOcclusionSettings",
        lua.create_function(move |lua, ()| {
            let s = audio.get(lua)?.borrow().occlusion_settings();
            let t = lua.create_table()?;
            t.set("strength", s.strength)?;
            t.set("layer_mask", s.layer_mask)?;
            t.set("voices_per_tick", s.voices_per_tick)?;
            t.set("loss_per_metre", s.loss_per_metre)?;
            Ok(t)
        }),
    )?;
    put(
        table,
        "SetOcclusionEnabled",
        lua.create_function(move |lua, (id, on): (EntityArg, bool)| {
            let scene = &*scene.get(lua)?;
            let id = id.live("Audio", "SetOcclusionEnabled")?;
            let mut scene = scene.borrow_mut();
            let mut source = scene
                .world
                .audio_mut(id)
                .ok_or_else(|| err(format!("entity {id} has no AudioSource")))?;
            audio_ops::set_occlusion_enabled(&mut source, on);
            Ok(())
        }),
    )?;
    put(
        table,
        "GetOcclusionEnabled",
        lua.create_function(move |lua, id: EntityArg| {
            let scene = &*scene.get(lua)?;
            let scene = scene.borrow();
            Ok(scene.world.audio(id.read()).map(|a| a.occlusion_enabled))
        }),
    )
}
