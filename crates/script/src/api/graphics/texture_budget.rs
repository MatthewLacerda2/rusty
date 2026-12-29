use super::super::{put, Reg};
use crate::api::ApiCell;
use rusty_core::settings::texture_budget::TextureBudget;
use rusty_core::settings::GraphicsSettings;

pub(super) fn register(
    lua: &mlua::Lua,
    table: &mlua::Table,
    graphics: ApiCell<GraphicsSettings>,
) -> Reg {
    put(
        table,
        "GetTextureBudget",
        lua.create_function(move |lua, ()| Ok(graphics.get(lua)?.borrow().texture_budget_mb())),
    )?;
    put(
        table,
        "SetTextureBudget",
        lua.create_function(move |lua, mb: f64| {
            let budget = TextureBudget::from_megabytes(mb).ok_or_else(|| {
                mlua::Error::RuntimeError("Graphics.SetTextureBudget: mb is NaN".to_string())
            })?;
            graphics.get(lua)?.borrow_mut().texture_budget = Some(budget);
            Ok(())
        }),
    )?;
    put(
        table,
        "ResetTextureBudget",
        lua.create_function(move |lua, ()| {
            graphics.get(lua)?.borrow_mut().texture_budget = None;
            Ok(())
        }),
    )
}
