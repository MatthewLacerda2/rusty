//! `Material.GetSurfaces`: each slot's surface and part sizes, in the world.

use mlua::Lua;

use super::{put, Reg};
use crate::api::entity_arg::EntityArg;
use crate::api::ApiCell;
use rusty_edit::authoring::material as mat_ops;
use rusty_scene::Scene;

pub fn register(lua: &Lua, table: &mlua::Table, scene: ApiCell<Scene>) -> Reg {
    put(
        table,
        "GetSurfaces",
        lua.create_function(move |lua, id: EntityArg| {
            let slots = mat_ops::surfaces(&scene.get(lua)?.borrow(), id.read());
            let list = lua.create_table()?;
            for slot in slots {
                let row = lua.create_table()?;
                row.set("surface", slot.surface)?;
                row.set("part_m", slot.part_m)?;
                row.set("w10", slot.size.map(|s| s.w10))?;
                row.set("w50", slot.size.map(|s| s.w50))?;
                row.set("up", slot.size.map(|s| s.up))?;
                list.push(row)?;
            }
            Ok(list)
        }),
    )
}

#[cfg(test)]
#[path = "measure_tests.rs"]
mod tests;
