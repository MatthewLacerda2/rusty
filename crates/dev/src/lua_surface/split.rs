//! `Editor.SplitScene` (`rusty_edit::split`): cut a scene file into a streamed world's pieces.

use glam::Vec3;
use mlua::{Lua, Value};

use rusty_script::api::{put, ApiCell, Reg};
use rusty_script::scripting::ConsoleLogs;

pub(super) fn verbs(table: &mlua::Table, lua: &Lua, console: ApiCell<ConsoleLogs>) -> Reg {
    put(
        table,
        "SplitScene",
        lua.create_function(move |lua, (path, cell): (String, Value)| {
            let refuse = |why: String| mlua::Error::runtime(format!("Editor.SplitScene: {why}"));
            let split = rusty_edit::split::split_scene(&path, cell_of(&cell).map_err(refuse)?)
                .map_err(refuse)?;
            let console = console.get(lua)?;
            for line in &split.dropped {
                console.borrow_mut().warn(format!(
                    "Editor.SplitScene: {line}: not written, as no reference crosses scenes"
                ));
            }
            Ok(split.manifest)
        }),
    )
}

/// A number (a cube) or an `{x, y, z}` table.
fn cell_of(cell: &Value) -> Result<Vec3, String> {
    let number = |v: Value| match v {
        Value::Number(n) => Some(n as f32),
        Value::Integer(i) => Some(i as f32),
        _ => None,
    };
    if let Some(side) = number(cell.clone()) {
        return Ok(Vec3::splat(side));
    }
    let Value::Table(t) = cell else {
        return Err("cell must be a number or an {x, y, z} table".to_string());
    };
    let axis = |key: &str| {
        let value = t.get::<Value>(key).unwrap_or(Value::Nil);
        number(value).ok_or_else(|| format!("cell.{key} must be a number"))
    };
    Ok(Vec3::new(axis("x")?, axis("y")?, axis("z")?))
}

#[cfg(test)]
#[path = "split_tests.rs"]
mod tests;
