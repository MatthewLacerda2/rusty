use mlua::{Lua, Table};

use rusty_core::application::Application;
use rusty_script::api::{put, ApiCell, Reg};

pub(super) fn register(lua: &Lua, table: &Table, app: ApiCell<Application>) -> Reg {
    put(
        table,
        "GetHardwareRays",
        lua.create_function(move |lua, ()| {
            Ok(app.get(lua)?.borrow().hardware_rays().unwrap_or(true))
        }),
    )?;
    put(
        table,
        "SetHardwareRays",
        lua.create_function(move |lua, on: mlua::Value| {
            let mlua::Value::Boolean(on) = on else {
                let got = on.type_name();
                return Err(mlua::Error::RuntimeError(format!(
                    "Debug.SetHardwareRays: on must be true or false, not a {got}"
                )));
            };
            app.get(lua)?.borrow_mut().set_hardware_rays(on);
            Ok(())
        }),
    )
}

#[cfg(test)]
#[path = "hardware_rays_tests.rs"]
mod tests;
