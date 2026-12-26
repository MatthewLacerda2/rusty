//! `Particles.SetDepthCollision`: how deep behind a seen surface a `Gpu` particle still hits.

use super::with_emitter;
use crate::api::entity_arg::EntityArg;
use crate::api::ApiCell;
use crate::api::{put, Reg};
use rusty_components::particle::DepthCollision;
use rusty_edit::authoring::particles as particle_ops;
use rusty_scene::Scene;

pub(super) fn register(lua: &mlua::Lua, table: &mlua::Table, scene: ApiCell<Scene>) -> Reg {
    put(
        table,
        "SetDepthCollision",
        lua.create_function(move |lua, (id, thickness): (EntityArg, f32)| {
            let id = id.live("Particles", "SetDepthCollision")?;
            with_emitter(&*scene.get(lua)?, id, |p| {
                particle_ops::set_depth_collision(p, DepthCollision { thickness });
            });
            Ok(())
        }),
    )
}
