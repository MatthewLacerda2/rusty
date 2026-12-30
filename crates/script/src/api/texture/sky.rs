use std::path::Path;

use mlua::{Lua, Table, Value};

use super::folder;
use crate::api::lua_json::{decode, recipe_json, to_lua};
use crate::api::{put, Reg};
use rusty_asset::sidecar::prepare_bake;
use rusty_snyder::sky::{Options, Sky, SkyBake};

/// The width of the smallest that still reads as a sky, and of the largest an import keeps.
const WIDTHS: std::ops::RangeInclusive<u32> = 1440..=8192;

pub(super) fn register(lua: &Lua, table: &Table) -> Reg {
    put(
        table,
        "BakeSky",
        lua.create_function(|lua, (options, path): (Value, String)| {
            let sky = bake(&options, &path, &rusty_core::project::root())
                .map_err(|e| mlua::Error::RuntimeError(format!("Texture.BakeSky: {e}")))?;
            to_lua(lua, &sky)
        }),
    )
}

fn bake(options: &Value, path: &str, root: &Path) -> Result<Sky, String> {
    let options = match options {
        Value::Nil => Options::default(),
        given => decode(recipe_json(given)?)?,
    };
    let [width, height] = options.size;
    if !WIDTHS.contains(&width) || u64::from(width) != 2 * u64::from(height) {
        return Err(format!(
            "size {width}x{height} is not a 2:1 size from 1440x720 to 8192x4096"
        ));
    }
    let bake = SkyBake::new(options, path)?;
    folder::make_parents(bake.path(), root)?;
    prepare_bake("Texture.BakeSky", (width, height), [bake.path()])?;
    bake.write()
}

#[cfg(test)]
#[path = "sky_tests.rs"]
mod tests;
