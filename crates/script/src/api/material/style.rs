//! `Material.ApplyStyle`: a whole model textured from a style file.

use std::path::Path;

use mlua::Lua;

use super::{put, Reg};
use crate::api::entity_arg::EntityArg;
use crate::api::ApiCell;
use rusty_edit::authoring::material as mat_ops;
use rusty_scene::Scene;

pub fn register(lua: &Lua, table: &mlua::Table, scene: ApiCell<Scene>) -> Reg {
    put(
        table,
        "ApplyStyle",
        lua.create_function(move |lua, (id, path): (EntityArg, String)| {
            let id = id.live("Material", "ApplyStyle")?;
            let root = rusty_core::project::root();
            let dir = Path::new(mat_ops::MAPS_DIR);
            let cell = scene.get(lua)?;
            let mut scene = cell.borrow_mut();
            let applied = mat_ops::apply_style(&mut scene, id, &path, &root, dir)
                .map_err(mlua::Error::RuntimeError)?;
            let done = lua.create_table()?;
            done.set("slots", applied.slots)?;
            done.set("kept", applied.kept)?;
            done.set("baked", applied.baked)?;
            done.set("reused", applied.reused)?;
            done.set("missing", Vec::from_iter(applied.missing))?;
            Ok(done)
        }),
    )
}

#[cfg(test)]
#[path = "style_tests.rs"]
mod tests;
