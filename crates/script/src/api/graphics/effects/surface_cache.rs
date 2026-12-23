use super::super::super::Reg;
use super::knobs::{self, register_flag};
use crate::api::ApiCell;
use rusty_edit::authoring::rendering::post_processing::surface_cache;
use rusty_scene::Scene;

pub(super) fn register(lua: &mlua::Lua, table: &mlua::Table, scene: ApiCell<Scene>) -> Reg {
    register_flag(
        lua,
        (table, scene),
        "SurfaceCacheActive",
        |vc| vc.surface_cache.active,
        surface_cache::set_active,
    )?;
    knobs::register(lua, table, scene, surface_cache::EFFECT.knobs)
}
