//! `Lighting.IsOutOfDate()`: Unity's Lighting window's out-of-date state, as data.

use mlua::{Lua, Table, Value};

use rusty_scene::Scene;
use rusty_script::api::{put, ApiCell, Reg};

/// `false` when the lightmaps match the scene, else one `{ kind, name, what }` per change.
pub(super) fn register(lua: &Lua, table: &Table, scene: ApiCell<Scene>) -> Reg {
    put(
        table,
        "IsOutOfDate",
        lua.create_function(move |lua, ()| {
            let report = scene.get(lua)?.borrow().lighting_out_of_date();
            if report.is_empty() {
                return Ok(Value::Boolean(false));
            }
            let out = lua.create_table()?;
            for change in report.changes {
                let row = lua.create_table()?;
                row.set("kind", change.kind.name())?;
                row.set("name", change.name)?;
                row.set("what", change.what)?;
                out.push(row)?;
            }
            Ok(Value::Table(out))
        }),
    )
}
