//! `Editor.BakeStandIns` (`bake::stand_ins`): a streamed world's stand-ins, from a script.

use std::path::Path;

use mlua::{Lua, Table, Value};

use rusty_lighting::stand_in::StandInSettings;
use rusty_scene::lighting::settings::{MAX_PAGE, MIN_PAGE};
use rusty_script::api::{put, ApiCell, Reg};
use rusty_script::scripting::ConsoleLogs;

use crate::bake::stand_ins::bake_stand_ins;

pub(super) fn verbs(table: &Table, lua: &Lua, console: ApiCell<ConsoleLogs>) -> Reg {
    put(
        table,
        "BakeStandIns",
        lua.create_function(move |lua, (manifest, options): (String, Option<Table>)| {
            let refuse = |why: String| mlua::Error::runtime(format!("Editor.BakeStandIns: {why}"));
            let settings = settings_of(options).map_err(refuse)?;
            // Empty root, as `Streaming.Open` reads a manifest.
            let written = bake_stand_ins(Path::new(""), &manifest, &settings).map_err(refuse)?;
            console.get(lua)?.borrow_mut().info(format!(
                "[Streaming] wrote {written} stand-ins for {manifest}"
            ));
            Ok(written)
        }),
    )
}

/// `{budget, atlas}`, each optional.
fn settings_of(options: Option<Table>) -> Result<StandInSettings, String> {
    let mut settings = StandInSettings::default();
    for pair in options.iter().flat_map(|t| t.pairs::<Value, Value>()) {
        let (key, value) = pair.map_err(|e| e.to_string())?;
        let number = match value {
            Value::Number(n) => Some(n),
            Value::Integer(i) => Some(i as f64),
            _ => None,
        };
        match key.as_string().map(|k| k.to_string_lossy()).as_deref() {
            Some("budget") => {
                settings.triangle_share = number
                    .filter(|n| (0.0..=1.0).contains(n))
                    .ok_or("budget must be a number from 0 to 1, a share of the triangles")?
                    as f32;
            }
            Some("atlas") => {
                let sides = f64::from(MIN_PAGE)..=f64::from(MAX_PAGE);
                settings.atlas_edge = number
                    .filter(|n| sides.contains(n) && n.fract() == 0.0)
                    .ok_or_else(|| {
                        format!("atlas must be a whole number from {MIN_PAGE} to {MAX_PAGE}")
                    })? as u32;
            }
            _ => {
                return Err(format!(
                    "unknown option {:?}; expected budget or atlas",
                    key.to_string().unwrap_or_default()
                ))
            }
        }
    }
    Ok(settings)
}

#[cfg(test)]
#[path = "stand_ins_tests.rs"]
mod tests;
