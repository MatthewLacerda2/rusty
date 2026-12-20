//! `Camera.SetViewMode` / `GetViewMode` / `ViewModes`: a camera's debug view mode
//! (`rusty_scene::view_mode`), dev builds only.

use mlua::Lua;

use crate::api::entity_arg::EntityArg;
use crate::api::{put, ApiCtx, Reg};
use rusty_scene::camera::main_camera;
use rusty_scene::view_mode::{names, ViewMode};
use rusty_scene::Scene;

/// The camera `id` names (`None` for the main view: its camera entity, else the free view
/// camera), or an error for an entity with no camera.
fn camera_key(scene: &Scene, verb: &str, id: EntityArg) -> mlua::Result<Option<u32>> {
    match id.get() {
        None => Ok(main_camera(scene)),
        Some(id) if scene.world.camera(id).is_some() => Ok(Some(id)),
        Some(id) => Err(mlua::Error::runtime(format!(
            "Camera.{verb}: entity {id} has no Camera"
        ))),
    }
}

pub(super) fn register(lua: &Lua, table: &mlua::Table, ctx: &ApiCtx) -> Reg {
    let scene = ctx.scene;
    put(
        table,
        "SetViewMode",
        lua.create_function(move |lua, (id, name): (EntityArg, String)| {
            let scene = scene.get(lua)?;
            let mut scene = scene.borrow_mut();
            let key = camera_key(&scene, "SetViewMode", id)?;
            let mode = ViewMode::parse(&name)
                .map_err(|e| mlua::Error::runtime(format!("Camera.SetViewMode: {e}")))?;
            scene.cameras.view_modes.set(key, mode);
            Ok(())
        }),
    )?;
    put(
        table,
        "GetViewMode",
        lua.create_function(move |lua, id: EntityArg| {
            let scene = scene.get(lua)?;
            let scene = scene.borrow();
            let key = camera_key(&scene, "GetViewMode", id)?;
            Ok(scene.view_mode(key).name())
        }),
    )?;
    put(
        table,
        "ViewModes",
        lua.create_function(move |_, ()| Ok(names())),
    )
}
