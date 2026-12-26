//! `Particles.SetCollisionSource` and `SetDepthCollision`: what a `Gpu` particle hits.

use super::with_emitter;
use crate::api::entity_arg::EntityArg;
use crate::api::ApiCell;
use crate::api::{put, Reg};
use rusty_components::particle::{CollisionSource, DepthCollision};
use rusty_edit::authoring::particles as particle_ops;
use rusty_scene::Scene;

pub(super) fn register(lua: &mlua::Lua, table: &mlua::Table, scene: ApiCell<Scene>) -> Reg {
    register_source(lua, table, scene)?;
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

fn register_source(lua: &mlua::Lua, table: &mlua::Table, scene: ApiCell<Scene>) -> Reg {
    put(
        table,
        "SetCollisionSource",
        lua.create_function(move |lua, (id, name): (EntityArg, String)| {
            let id = id.live("Particles", "SetCollisionSource")?;
            let source = CollisionSource::parse(&name).ok_or_else(|| {
                mlua::Error::RuntimeError(format!(
                    "SetCollisionSource: unknown collision source {name:?} (want one of {})",
                    CollisionSource::names()
                ))
            })?;
            with_emitter(&*scene.get(lua)?, id, |p| {
                particle_ops::set_collision_source(p, source);
            });
            Ok(())
        }),
    )
}
