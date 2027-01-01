//! A VM installs the surface once, when it starts, so every dev entry point calls
//! [`install_api`] before its first Lua VM: one started earlier never has these verbs.

// sorted: one module per dev namespace; kept in order so parallel branches don't collide
mod backup;
mod bake;
mod bake_report;
mod capture;
mod debug;
mod editor;
mod game_view;
mod generate;
mod impostor;
mod ray_mesh;
mod sound_paths;
mod split;
mod stand_ins;

use std::sync::Once;

use mlua::Lua;

use rusty_script::api::{self, ApiCtx, Reg};

pub fn install_api() {
    static INSTALL: Once = Once::new();
    INSTALL.call_once(|| api::extend(register));
}

fn register(lua: &Lua, ctx: &ApiCtx) -> Reg {
    // sorted: each registrar adds its own table or extends one `api` made
    bake::register(lua, ctx)?;
    bake_report::register(lua, ctx)?;
    capture::register(lua, ctx)?;
    debug::register(lua, ctx)?;
    editor::register(lua, ctx)?;
    generate::register(lua, ctx)?;
    sound_paths::register(lua, ctx)
}

#[cfg(test)]
mod bake_report_tests;
#[cfg(test)]
mod editor_tests;
#[cfg(test)]
mod game_view_tests;
#[cfg(test)]
mod gizmo_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod view_mode_tests;
