//! `Particles.SetLights`: turns the *Lights* module on or off, keeping the settings it is not
//! given.

use super::with_emitter;
use crate::api::entity_arg::EntityArg;
use crate::api::ApiCell;
use crate::api::{put, Reg};
use rusty_edit::authoring::particles as particle_ops;
use rusty_scene::Scene;

pub(super) fn register(lua: &mlua::Lua, table: &mlua::Table, scene: ApiCell<Scene>) -> Reg {
    put(
        table,
        "SetLights",
        lua.create_function(
            move |lua, (id, enabled, opts): (EntityArg, bool, Option<mlua::Table>)| {
                let id = id.live("Particles", "SetLights")?;
                let number = |key: &str| match &opts {
                    Some(o) => o.get::<Option<f32>>(key),
                    None => Ok(None),
                };
                let ratio = number("ratio")?;
                let max_lights = number("max_lights")?;
                let (intensity, range) = (number("intensity")?, number("range")?);
                with_emitter(&*scene.get(lua)?, id, |p| {
                    let mut lights = p.lights;
                    lights.enabled = enabled;
                    lights.ratio = ratio.unwrap_or(lights.ratio);
                    // A float cast saturates: a negative or NaN count is 0.
                    lights.max_lights = max_lights.map_or(lights.max_lights, |n| n as u32);
                    lights.intensity = intensity.unwrap_or(lights.intensity);
                    lights.range = range.unwrap_or(lights.range);
                    particle_ops::set_lights(p, lights);
                });
                Ok(())
            },
        ),
    )
}
