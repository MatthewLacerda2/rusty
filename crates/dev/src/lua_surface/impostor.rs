//! `Editor.BakeImpostor` (`bake::impostor`): an object's far picture, from a script.

use mlua::{Lua, Table, Value};

use rusty_scene::Scene;
use rusty_script::api::{put, ApiCell, Reg};

use crate::bake::impostor::{bake_impostor, ImpostorSettings, MAX_ATLAS, MIN_ATLAS};

pub(super) fn verbs(table: &Table, lua: &Lua, scene: ApiCell<Scene>) -> Reg {
    put(
        table,
        "BakeImpostor",
        lua.create_function(
            move |lua, (id, name, options): (u32, String, Option<Table>)| {
                let refuse =
                    |why: String| mlua::Error::runtime(format!("Editor.BakeImpostor: {why}"));
                let settings = settings_of(options).map_err(refuse)?;
                let scene = scene.get(lua)?;
                let mut scene = scene.borrow_mut();
                bake_impostor(&mut scene, id, &name, &settings).map_err(refuse)
            },
        ),
    )
}

/// `{atlas, height}`, each optional.
fn settings_of(options: Option<Table>) -> Result<ImpostorSettings, String> {
    let mut settings = ImpostorSettings::default();
    for pair in options.iter().flat_map(|t| t.pairs::<Value, Value>()) {
        let (key, value) = pair.map_err(|e| e.to_string())?;
        let number = match value {
            Value::Number(n) => Some(n),
            Value::Integer(i) => Some(i as f64),
            _ => None,
        };
        match key.as_string().map(|k| k.to_string_lossy()).as_deref() {
            Some("atlas") => {
                let sides = f64::from(MIN_ATLAS)..=f64::from(MAX_ATLAS);
                let edge = number.filter(|n| sides.contains(n) && n.fract() == 0.0);
                let edge = edge.ok_or_else(|| {
                    format!("atlas must be a whole number from {MIN_ATLAS} to {MAX_ATLAS}")
                })?;
                settings.atlas = (edge as u32).next_power_of_two();
            }
            Some("height") => {
                let height = number.filter(|n| *n > 0.0 && *n <= 1.0);
                let height = height.ok_or("height must be a share of the screen, over 0 to 1")?;
                settings.height = Some(height as f32);
            }
            _ => {
                return Err(format!(
                    "unknown option {:?}; expected atlas or height",
                    key.to_string().unwrap_or_default()
                ))
            }
        }
    }
    Ok(settings)
}

#[cfg(test)]
#[path = "impostor_tests.rs"]
mod tests;
