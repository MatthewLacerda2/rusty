//! `Debug.Stats().video_memory`.

use mlua::{Lua, Result, Table};
use rusty_core::frame_stats::VideoMemory;

pub(super) fn to_lua(lua: &Lua, memory: &VideoMemory) -> Result<Table> {
    let parts = lua.create_table()?;
    for part in &memory.parts {
        let row = lua.create_table()?;
        row.set("held", part.held)?;
        row.set("limit", part.limit)?;
        row.set("wanted", part.wanted)?;
        parts.set(part.name, row)?;
    }
    if let Some(held) = memory.other() {
        let row = lua.create_table()?;
        row.set("held", held)?;
        parts.set("other", row)?;
    }
    let out = lua.create_table()?;
    if let Some(card) = memory.card {
        out.set("total", card.total)?;
        out.set("free", card.free)?;
        out.set("used", card.used)?;
    }
    out.set("parts", parts)?;
    Ok(out)
}

#[cfg(test)]
#[path = "memory_tests.rs"]
mod tests;
