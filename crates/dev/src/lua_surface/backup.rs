//! `Editor`'s scene-backup verbs (`rusty_edit::backups`): restore or dismiss one, and the
//! prune setting.

use std::path::Path;

use mlua::Lua;

use rusty_core::application::Application;
use rusty_scene::Scene;
use rusty_script::api::{put, ApiCell, Reg};

pub(super) fn verbs(
    table: &mlua::Table,
    lua: &Lua,
    app: ApiCell<Application>,
    scene: ApiCell<Scene>,
) -> Reg {
    put(
        table,
        "RestoreBackup",
        lua.create_function(move |lua, backup: String| {
            let refuse = |why: String| mlua::Error::runtime(format!("Editor.RestoreBackup: {why}"));
            if scene.get(lua)?.borrow().is_playing() {
                return Err(refuse("refused in Play: stop Play first".to_string()));
            }
            rusty_edit::backups::restore(Path::new(&backup)).map_err(refuse)
        }),
    )?;
    put(
        table,
        "DismissBackup",
        lua.create_function(|_, backup: String| {
            let dismissed = rusty_edit::backups::dismiss(Path::new(&backup));
            dismissed.map_err(|e| mlua::Error::runtime(format!("Editor.DismissBackup: {e}")))
        }),
    )?;
    put(
        table,
        "SetBackupPruning",
        lua.create_function(move |lua, on: bool| {
            let saved = app.get(lua)?.borrow_mut().set_backup_pruning(on);
            saved.map_err(|e| mlua::Error::runtime(format!("Editor.SetBackupPruning: {e}")))
        }),
    )?;
    put(
        table,
        "GetBackupPruning",
        lua.create_function(move |lua, ()| Ok(app.get(lua)?.borrow_mut().backup_settings().prune)),
    )
}

#[cfg(test)]
#[path = "backup_tests.rs"]
mod tests;
