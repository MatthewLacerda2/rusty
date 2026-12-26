//! `Particles.SetNoise` / `SetForce` / `SetVortex` / `SetAttract`: each changes what it names and
//! keeps the rest of that force. Curves are authored (`Component.Set`, the inspector).

use glam::Vec3;

use super::with_emitter;
use crate::api::entity_arg::EntityArg;
use crate::api::ApiCell;
use crate::api::{put, Reg};
use rusty_edit::authoring::particles as particle_ops;
use rusty_scene::Scene;

fn number(opts: Option<&mlua::Table>, key: &str, held: f32) -> mlua::Result<f32> {
    let Some(opts) = opts else { return Ok(held) };
    Ok(opts.get::<Option<f32>>(key)?.unwrap_or(held))
}

fn vector(opts: Option<&mlua::Table>, held: Vec3) -> mlua::Result<Vec3> {
    Ok(Vec3::new(
        number(opts, "x", held.x)?,
        number(opts, "y", held.y)?,
        number(opts, "z", held.z)?,
    ))
}

type Opts = (EntityArg, f32, Option<mlua::Table>);

pub(super) fn register(lua: &mlua::Lua, table: &mlua::Table, scene: ApiCell<Scene>) -> Reg {
    put(
        table,
        "SetNoise",
        lua.create_function(move |lua, (id, strength, opts): Opts| {
            let id = id.live("Particles", "SetNoise")?;
            let o = opts.as_ref();
            let mut result = Ok(());
            with_emitter(&*scene.get(lua)?, id, |p| {
                let mut noise = p.forces.noise;
                noise.strength = strength;
                result = (|| {
                    noise.frequency = number(o, "frequency", noise.frequency)?;
                    noise.scroll_speed = number(o, "scroll_speed", noise.scroll_speed)?;
                    noise.octaves = number(o, "octaves", noise.octaves as f32)? as u32;
                    particle_ops::set_noise(p, noise);
                    Ok(())
                })();
            });
            result
        }),
    )?;
    put(
        table,
        "SetForce",
        lua.create_function(move |lua, (id, x, y, z): (EntityArg, f32, f32, f32)| {
            let id = id.live("Particles", "SetForce")?;
            with_emitter(&*scene.get(lua)?, id, |p| {
                let mut force = p.forces.force.clone();
                force.acceleration = Vec3::new(x, y, z);
                particle_ops::set_force(p, force);
            });
            Ok(())
        }),
    )?;
    put(
        table,
        "SetVortex",
        lua.create_function(move |lua, (id, strength, opts): Opts| {
            let id = id.live("Particles", "SetVortex")?;
            let o = opts.as_ref();
            let mut result = Ok(());
            with_emitter(&*scene.get(lua)?, id, |p| {
                let mut vortex = p.forces.vortex;
                vortex.strength = strength;
                result = (|| {
                    vortex.pull = number(o, "pull", vortex.pull)?;
                    vortex.axis = vector(o, vortex.axis)?;
                    particle_ops::set_vortex(p, vortex);
                    Ok(())
                })();
            });
            result
        }),
    )?;
    put(
        table,
        "SetAttract",
        lua.create_function(move |lua, (id, strength, opts): Opts| {
            let id = id.live("Particles", "SetAttract")?;
            let o = opts.as_ref();
            let mut result = Ok(());
            with_emitter(&*scene.get(lua)?, id, |p| {
                let mut attract = p.forces.attract;
                attract.strength = strength;
                result = (|| {
                    attract.radius = number(o, "radius", attract.radius)?;
                    attract.point = vector(o, attract.point)?;
                    particle_ops::set_attract(p, attract);
                    Ok(())
                })();
            });
            result
        }),
    )
}
