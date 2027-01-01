//! `Audio.BakePaths` and `Debug.DrawSoundPaths`.

mod draw;
mod label;

use mlua::{Lua, Table, Value};

use crate::bake::sound::{bake_sound_paths, last_asked};
use rusty_acoustics::Settings;
use rusty_script::api::{global_table, put, ApiCtx, Reg};

pub(super) fn register(lua: &Lua, ctx: &ApiCtx) -> Reg {
    draw::register(lua, ctx.scene, ctx.console)?;
    let (scene, scene_path, nav, console) = (ctx.scene, ctx.scene_path, ctx.nav, ctx.console);
    put(
        &global_table(lua, "Audio")?,
        "BakePaths",
        lua.create_function(move |lua, opts: Option<Table>| {
            let scene = &*scene.get(lua)?;
            let mut scene = scene.borrow_mut();
            let settings = asked(last_asked(&scene), opts)?;
            let path = scene_path.get(lua)?.borrow().clone();
            let nav = &*nav.get(lua)?;
            let nav = nav.borrow();
            let r = bake_sound_paths(&mut scene, path.as_deref(), Some(&nav), settings)
                .map_err(mlua::Error::external)?;
            let console = console.get(lua)?;
            console
                .borrow_mut()
                .info(format!("[Audio] {}", r.summary()));
            let out = lua.create_table()?;
            out.set("zones", r.zones)?;
            out.set("openings", r.openings)?;
            out.set("points", r.points)?;
            out.set("links", r.links)?;
            out.set("bytes", r.bytes)?;
            Ok(out)
        }),
    )
}

/// Metres and cubic metres a setting may be.
const MOST: [f64; 2] = [10.0, 1.0e6];

fn asked(mut settings: Settings, opts: Option<Table>) -> mlua::Result<Settings> {
    let Some(opts) = opts else {
        return Ok(settings);
    };
    let bad = |why: String| mlua::Error::runtime(format!("Audio.BakePaths: {why}"));
    for pair in opts.pairs::<String, Value>() {
        let (key, value) = pair?;
        let (to, most) = match key.as_str() {
            "min_opening" => (&mut settings.min_opening, MOST[0]),
            "min_zone" => (&mut settings.min_zone, MOST[1]),
            _ => {
                let known = "min_opening, min_zone";
                return Err(bad(format!("unknown setting '{key}' ({known})")));
            }
        };
        let number = match value {
            Value::Integer(i) => Some(i as f64),
            Value::Number(n) => Some(n),
            _ => None,
        };
        let number = number.filter(|v| (0.0..=most).contains(v));
        *to = number.ok_or_else(|| bad(format!("'{key}' must be a number, 0 to {most}")))? as f32;
    }
    Ok(settings)
}

#[cfg(test)]
mod tests;
