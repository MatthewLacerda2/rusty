mod arrays;
mod depth_collision;
mod forces;
mod gpu;
mod lights;
mod live;
mod reactive;
mod render;
mod space;
mod trails;

use std::cell::RefCell;

use mlua::Lua;

use crate::api::entity_arg::EntityArg;
use crate::api::ApiCell;
use crate::api::{put, Reg};
use rusty_components::{EmitFrom, EmitShape, SubEmitTrigger};
use rusty_core::curve::{ColorRange, Range};
use rusty_edit::authoring::particles as particle_ops;
use rusty_scene::Scene;

pub fn register(lua: &Lua, scene: ApiCell<Scene>) -> Reg {
    let table = lua.create_table().map_err(|e| e.to_string())?;

    register_emission(lua, &table, scene)?;
    register_tuning(lua, &table, scene)?;
    register_shape(lua, &table, scene)?;
    register_start(lua, &table, scene)?;
    register_state(lua, &table, scene)?;
    render::register(lua, &table, scene)?;
    space::register(lua, &table, scene)?;
    reactive::register(lua, &table, scene)?;
    depth_collision::register(lua, &table, scene)?;
    forces::register(lua, &table, scene)?;
    trails::register(lua, &table, scene)?;
    lights::register(lua, &table, scene)?;
    live::register(lua, &table, scene)?;
    arrays::register(lua, &table, scene)?;

    lua.globals()
        .set("Particles", table)
        .map_err(|e| e.to_string())
}

fn register_emission(lua: &mlua::Lua, table: &mlua::Table, scene: ApiCell<Scene>) -> Reg {
    put(
        table,
        "Emit",
        lua.create_function(move |lua, (id, count): (EntityArg, u32)| {
            let scene = &*scene.get(lua)?;
            let id = id.live("Particles", "Emit")?;
            let spawned = scene.borrow_mut().emit_particles(id, count);
            Ok(spawned)
        }),
    )?;

    put(
        table,
        "Burst",
        lua.create_function(move |lua, id: EntityArg| {
            let scene = &*scene.get(lua)?;
            let id = id.live("Particles", "Burst")?;
            let spawned = scene.borrow_mut().emit_particles(id, None);
            Ok(spawned)
        }),
    )
}

fn register_tuning(lua: &mlua::Lua, table: &mlua::Table, scene: ApiCell<Scene>) -> Reg {
    put(
        table,
        "SetActive",
        lua.create_function(move |lua, (id, active): (EntityArg, bool)| {
            let scene = &*scene.get(lua)?;
            let id = id.live("Particles", "SetActive")?;
            let mut scene = scene.borrow_mut();
            if let Some(mut c) = scene.world.particles_mut(id) {
                particle_ops::set_active(&mut c, active);
            }
            Ok(())
        }),
    )?;

    put(
        table,
        "SetRate",
        lua.create_function(move |lua, (id, rate): (EntityArg, f32)| {
            let scene = &*scene.get(lua)?;
            let id = id.live("Particles", "SetRate")?;
            let mut scene = scene.borrow_mut();
            if let Some(mut c) = scene.world.particles_mut(id) {
                particle_ops::set_rate(&mut c, rate);
            }
            Ok(())
        }),
    )
}

fn register_shape(lua: &mlua::Lua, table: &mlua::Table, scene: ApiCell<Scene>) -> Reg {
    // `SetShape(id, kind, opts?)` — opts: radius, angle (cone, degrees), x/y/z (box
    // size), surface, target (mesh), density (dissolve). Returns false (and changes nothing) for
    // an unknown kind.
    put(
        table,
        "SetShape",
        lua.create_function(
            move |lua, (id, kind, opts): (EntityArg, String, Option<mlua::Table>)| {
                let id = id.live("Particles", "SetShape")?;
                let get = |k: &str, d: f32| opts.as_ref().and_then(|o| o.get(k).ok()).unwrap_or(d);
                let size = glam::Vec3::new(get("x", 1.0), get("y", 1.0), get("z", 1.0));
                let surface: bool = opts
                    .as_ref()
                    .and_then(|o| o.get("surface").ok())
                    .unwrap_or(false);
                let from = if surface {
                    EmitFrom::Surface
                } else {
                    EmitFrom::Volume
                };
                let Some(mut shape) =
                    EmitShape::from_parts(&kind, get("radius", 1.0), get("angle", 25.0), size)
                else {
                    return Ok(false);
                };
                if let (EmitShape::Mesh { target, .. }, Some(opts)) = (&mut shape, &opts) {
                    *target = opts.get("target")?;
                }
                if let EmitShape::Dissolve { density } = &mut shape {
                    *density = get("density", 1.0);
                }
                with_emitter(&*scene.get(lua)?, id, |p| {
                    particle_ops::set_shape(p, shape);
                    particle_ops::set_emit_from(p, from);
                });
                Ok(true)
            },
        ),
    )?;
    put(
        table,
        "SetDirection",
        lua.create_function(move |lua, (id, x, y, z): (EntityArg, f32, f32, f32)| {
            let id = id.live("Particles", "SetDirection")?;
            let dir = glam::Vec3::new(x, y, z);
            with_emitter(&*scene.get(lua)?, id, |p| {
                particle_ops::set_direction(p, dir)
            });
            Ok(())
        }),
    )
}

fn register_start(lua: &mlua::Lua, table: &mlua::Table, scene: ApiCell<Scene>) -> Reg {
    type RangeOp = fn(&mut rusty_scene::ParticleEmitterComponent, Range);
    let ranges: [(&str, RangeOp); 3] = [
        ("SetLifetime", particle_ops::set_lifetime),
        ("SetSpeed", particle_ops::set_speed),
        ("SetSize", particle_ops::set_size),
    ];
    for (name, op) in ranges {
        put(
            table,
            name,
            lua.create_function(move |lua, (id, min, max): (EntityArg, f32, Option<f32>)| {
                let id = id.live("Particles", name)?;
                let range = Range::new(min, max.unwrap_or(min));
                with_emitter(&*scene.get(lua)?, id, |p| op(p, range));
                Ok(())
            }),
        )?;
    }
    put(
        table,
        "SetColor",
        lua.create_function(
            move |lua, (id, r, g, b, a): (EntityArg, f32, f32, f32, Option<f32>)| {
                let id = id.live("Particles", "SetColor")?;
                let color = ColorRange::constant([r, g, b, a.unwrap_or(1.0)]);
                with_emitter(&*scene.get(lua)?, id, |p| particle_ops::set_color(p, color));
                Ok(())
            },
        ),
    )?;
    put(
        table,
        "SetSubEmitter",
        lua.create_function(
            move |lua, (id, trigger, target): (EntityArg, String, EntityArg)| {
                let id = id.live("Particles", "SetSubEmitter")?;
                let target = target.get();
                let Some(trigger) = SubEmitTrigger::parse(&trigger) else {
                    return Ok(false);
                };
                with_emitter(&*scene.get(lua)?, id, |p| {
                    particle_ops::set_sub_emitter(p, trigger, target)
                });
                Ok(true)
            },
        ),
    )
}

fn register_state(lua: &mlua::Lua, table: &mlua::Table, scene: ApiCell<Scene>) -> Reg {
    put(
        table,
        "IsActive",
        lua.create_function(move |lua, id: EntityArg| {
            let scene = &*scene.get(lua)?;
            let scene = scene.borrow();
            let active = scene.world.particles(id.read()).map(|p| p.active);
            Ok(active.unwrap_or(false))
        }),
    )?;

    put(
        table,
        "GetCount",
        lua.create_function(move |lua, id: EntityArg| {
            let scene = &*scene.get(lua)?;
            let scene = scene.borrow();
            let count = scene
                .world
                .particles(id.read())
                .map(|p| p.live_count() as u32);
            Ok(count.unwrap_or(0))
        }),
    )?;

    put(
        table,
        "Clear",
        lua.create_function(move |lua, id: EntityArg| {
            let id = id.live("Particles", "Clear")?;
            with_emitter(&*scene.get(lua)?, id, |p| p.clear_particles());
            Ok(())
        }),
    )
}

/// Mutate the emitter on entity `id` if it has one (no-op otherwise).
pub(super) fn with_emitter(
    scene: &RefCell<Scene>,
    id: u32,
    f: impl FnOnce(&mut rusty_scene::ParticleEmitterComponent),
) {
    let mut scene = scene.borrow_mut();
    let guard = scene.world.particles_mut(id);
    if let Some(mut p) = guard {
        f(&mut p);
    }
}
