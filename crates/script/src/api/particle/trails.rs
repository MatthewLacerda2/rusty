//! `Particles.SetTrails`: the share of particles with a trail, and what it is given of the
//! rest. The style is authored (`Component.Set`, the inspector).

use super::with_emitter;
use crate::api::entity_arg::EntityArg;
use crate::api::ApiCell;
use crate::api::{put, Reg};
use rusty_edit::authoring::particles as particle_ops;
use rusty_scene::Scene;

pub(super) fn register(lua: &mlua::Lua, table: &mlua::Table, scene: ApiCell<Scene>) -> Reg {
    put(
        table,
        "SetTrails",
        lua.create_function(
            move |lua, (id, ratio, opts): (EntityArg, f32, Option<mlua::Table>)| {
                let id = id.live("Particles", "SetTrails")?;
                let number = |key: &str| match &opts {
                    Some(o) => o.get::<Option<f32>>(key),
                    None => Ok(None),
                };
                let (time, distance) = (number("time")?, number("min_vertex_distance")?);
                with_emitter(&*scene.get(lua)?, id, |p| {
                    let mut trails = p.trails.clone();
                    trails.ratio = ratio;
                    trails.time = time.unwrap_or(trails.time);
                    trails.min_vertex_distance = distance.unwrap_or(trails.min_vertex_distance);
                    particle_ops::set_trails(p, trails);
                });
                Ok(())
            },
        ),
    )
}
